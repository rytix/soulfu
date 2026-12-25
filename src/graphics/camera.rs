// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A camera that follows somebody from behind.  There's one for everybody together, and one for each player while the
//! screen is split.

use crate::base::defs::{
    CAMERA_ROTATION_RATE, MAX_CAMERA_DISTANCE, MAX_CAMERA_Y, MIN_CAMERA_DISTANCE, MIN_CAMERA_Y, PI,
};
use crate::game::{cos, sin};

/// Where it goes by itself.
const USUAL_DISTANCE: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Around, and up
    pub turn: [u16; 2],
    /// What it still has to turn
    pub turn_add: [i32; 2],
    pub distance: f32,
    pub wanted_distance: f32,
    /// What it looks at
    pub target: [f32; 3],
}

/// What a camera has to show.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub place: [f32; 3],
    /// So that everything of it fits
    pub extra_distance: f32,
}

impl Camera {
    /// Goes on for some frames, and for one more.  The weights are for what it looked at before, and the second one is
    /// for its height.
    pub fn follow(&mut self, goal: Goal, frames: u16, [weight, z_weight]: [f32; 2]) {
        for _ in 0..=frames {
            for (i, weight) in [weight, weight, z_weight].into_iter().enumerate() {
                self.target[i] = self.target[i] * weight + goal.place[i] * (1.0 - weight);
            }
            self.distance =
                self.distance * 0.90 + self.wanted_distance * 0.05 + (self.distance + goal.extra_distance) * 0.05;
            self.wanted_distance = self.wanted_distance * 0.99 + USUAL_DISTANCE * 0.01;
            for (turn, add) in self.turn.iter_mut().zip(&mut self.turn_add) {
                let step = *add >> 4;
                *turn = turn.wrapping_add(step as u16);
                *add -= step;
            }
        }
        if (self.turn[1] as i16) < MIN_CAMERA_Y as i16 {
            self.turn[1] = MIN_CAMERA_Y;
        }
        self.turn[1] = self.turn[1].min(MAX_CAMERA_Y);
    }

    pub fn shake(&mut self, offset: [f32; 3]) {
        for (target, offset) in self.target.iter_mut().zip(offset) {
            *target += offset;
        }
    }

    /// Where it is.
    pub fn place(&self) -> [f32; 3] {
        let [around, up] = self.turn.map(|turn| (turn as i32 * 2) as f32 * PI / 65536.0);
        let way = [sin(around) * cos(up), cos(around) * cos(up), sin(up)];
        std::array::from_fn(|i| way[i] * self.distance + self.target[i])
    }

    /// Where the right side of the screen is, seen from above.
    pub fn side(&self) -> [f32; 2] {
        let around = (self.turn[0] as i32 * 2) as f32 * PI / 65536.0;
        [cos(around), -sin(around)]
    }

    pub fn zoom(&mut self, by: f32) {
        self.wanted_distance = (self.wanted_distance + by).clamp(MIN_CAMERA_DISTANCE, MAX_CAMERA_DISTANCE);
    }

    /// Turns it around and up, as far as the mouse has moved.
    pub fn rotate(&mut self, [around, up]: [f32; 2]) {
        self.turn_add[0] += (around * CAMERA_ROTATION_RATE) as i32;
        self.turn_add[1] += (up * CAMERA_ROTATION_RATE) as i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOAL: Goal = Goal { place: [10.0, -20.0, 4.0], extra_distance: 0.0 };

    fn camera() -> Camera {
        Camera { turn: [0, 8000], turn_add: [0; 2], distance: 35.0, wanted_distance: 35.0, target: [0.0; 3] }
    }

    #[test]
    fn it_goes_to_its_goal() {
        let mut camera = camera();
        camera.follow(GOAL, 1000, [0.95, 0.99]);
        assert!(camera.target.iter().zip(GOAL.place).all(|(a, b)| (a - b).abs() < 0.01), "{camera:?}");
        assert!((camera.distance - USUAL_DISTANCE).abs() < 0.1);
        // Without weights it's there at once
        let mut other = super::tests::camera();
        other.follow(GOAL, 1, [0.0; 2]);
        assert_eq!(other.target, GOAL.place);
    }

    #[test]
    fn it_never_looks_from_below_or_straight_down() {
        for (add, limit) in [(-90000, MIN_CAMERA_Y), (90000, MAX_CAMERA_Y)] {
            let mut camera = Camera { turn_add: [0, add], ..camera() };
            for _ in 0..100 {
                camera.follow(GOAL, 1, [0.95, 0.99]);
            }
            assert_eq!(camera.turn[1], limit);
        }
    }

    #[test]
    fn its_right_side_is_across_from_where_it_is() {
        for turn in [0, 9000, 30000, 50000] {
            let camera = Camera { turn: [turn, 8000], ..camera() };
            let ([x, y, z], [side_x, side_y]) = (camera.place(), camera.side());
            assert!(z > 0.0);
            assert!((x * side_x + y * side_y).abs() < 0.001);
        }
    }

    #[test]
    fn its_distance_has_limits() {
        let mut camera = camera();
        camera.zoom(-1000.0);
        assert_eq!(camera.wanted_distance, MIN_CAMERA_DISTANCE);
        camera.zoom(1000.0);
        assert_eq!(camera.wanted_distance, MAX_CAMERA_DISTANCE);
    }
}
