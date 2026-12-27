// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The body of the Giant Centipede.  Its model is straight, but the game bends it, so that each part goes where the
//! head has been before.  That only changes what is seen: it still collides like everybody else.

use crate::prelude::*;
use std::collections::VecDeque;

/// The body has parts of 7 bones, from the head to the tail.  The bones before and after them belong to the head.
const PARTS: usize = 8;
const BONES_OF_PART: usize = 7;
const BONES: usize = 61;
/// From one part to the next one
const PART_LENGTH: f32 = 0.73;
/// How far the first part is in front of the middle
const HEAD: f32 = 2.07;

const MAX_POINTS: usize = 128;
/// The head has to move this far before the trail remembers another point
const POINT_DISTANCE: f32 = 0.08;
/// Who moves farther than this in a frame didn't walk there
const JUMP: f32 = 3.0;
/// The parts go up and down with the floor, but not more than this
const MAX_SLOPE: f32 = 0.8;

fn length([x, y]: [f32; 2]) -> f32 {
    (x * x + y * y).sqrt()
}

fn way(from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    [to[X] - from[X], to[Y] - from[Y]]
}

/// A place at some distance into a direction.
fn go(from: [f32; 2], direction: [f32; 2], distance: f32) -> [f32; 2] {
    [from[X] + direction[X] * distance, from[Y] + direction[Y] * distance]
}

/// Turns something that looked into the first direction, so that it looks into the second one.
fn turn([x, y]: [f32; 2], from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    let front = x * from[X] + y * from[Y];
    let side = x * from[Y] - y * from[X];
    [front * to[X] + side * to[Y], front * to[Y] - side * to[X]]
}

/// Where the head was, with the newest place first.
#[derive(Clone)]
struct Trail {
    middle: [f32; 2],
    points: VecDeque<[f32; 2]>,
}

/// Where a part of the body is, and where it looks to.
#[derive(Clone, Copy, Debug)]
struct Part {
    place: [f32; 2],
    front: [f32; 2],
}

impl Trail {
    /// As if it came here on a straight way.
    fn new(middle: [f32; 2], front: [f32; 2]) -> Self {
        Trail { middle, points: VecDeque::from([go(middle, front, HEAD)]) }
    }

    fn walk(&mut self, middle: [f32; 2], front: [f32; 2]) {
        if length(way(self.middle, middle)) > JUMP {
            *self = Trail::new(middle, front);
            return;
        }
        self.middle = middle;
        let head = go(middle, front, HEAD);
        if length(way(self.points[0], head)) > POINT_DISTANCE {
            self.points.truncate(MAX_POINTS - 1);
            self.points.push_front(head);
        }
    }

    /// Follows the trail back.  What is behind its end is straight.
    fn part(&self, front: [f32; 2], mut distance: f32) -> Part {
        let mut part = Part { place: go(self.middle, front, HEAD), front };
        for &point in &self.points {
            let step = way(point, part.place);
            let step_length = length(step);
            if step_length > 0.0001 {
                part.front = step.map(|i| i / step_length);
            }
            if distance <= step_length {
                break;
            }
            distance -= step_length;
            part.place = point;
        }
        part.place = go(part.place, part.front, -distance);
        part
    }

    fn parts(&self, front: [f32; 2]) -> [Part; PARTS] {
        std::array::from_fn(|i| self.part(front, PART_LENGTH * i as f32))
    }
}

fn part_of_bone(bone: usize) -> usize {
    match bone.checked_sub(1) {
        Some(bone) if bone < PARTS * BONES_OF_PART => bone / BONES_OF_PART,
        _ => 0,
    }
}

#[derive(Clone, Default)]
pub struct CentipedeState {
    /// By the number of the character
    trails: Vec<Option<Trail>>,
}

impl CentipedeState {
    fn walk(&mut self, number: usize, middle: [f32; 2], front: [f32; 2]) -> [Part; PARTS] {
        if self.trails.len() <= number {
            self.trails.resize_with(number + 1, || None);
        }
        let trail = self.trails[number].get_or_insert_with(|| Trail::new(middle, front));
        trail.walk(middle, front);
        trail.parts(front)
    }

    fn forget(&mut self, number: usize) {
        if let Some(trail) = self.trails.get_mut(number) {
            *trail = None;
        }
    }
}

impl Game {
    fn is_centipede(&self, ch: Character) -> bool {
        let model = self.sdf_find_filetype("JGCENTI", SDF_FILE_IS_RDY);
        model != NULL
            && self.object.main_character_on[ch.number() as usize] != 0
            && self.model_slot_get_ptr(ch.base_model().ptr()) == self.sdf_index_get_data(model)
    }

    /// Bends all centipedes, after their bones have been put into the room.
    pub fn centipedes_bend(&mut self) {
        for i in 0..MAX_CHARACTER {
            let ch = Character::nth(i as u32);
            let bones = self.character.temp_character_bone_frame[i as usize];
            if bones == NULL || !self.is_centipede(ch) {
                self.centipede.forget(i as usize);
                continue;
            }
            let front = [self.mem.get(ch.front_x()), self.mem.get(ch.front_y())];
            let flat = length(front);
            if flat > 0.1 {
                self.centipede_bend(ch, bones, front.map(|i| i / flat));
            }
        }
    }

    fn centipede_bend(&mut self, ch: Character, bones: Ptr, front: [f32; 2]) {
        let middle = [self.mem.get(ch.x()), self.mem.get(ch.y())];
        let parts = self.centipede.walk(ch.number() as usize, middle, front);
        let floor = |[x, y]: [f32; 2]| self.room_heightmap_height(self.common.roombuffer, x, y);
        let slopes = parts.map(|part| (floor(part.place) - floor(middle)).clamp(-MAX_SLOPE, MAX_SLOPE));

        // Every bone has two normals, and after all of them come two joints for every bone
        let joints = bones + BONES as u32 * 24;
        for bone in 0..BONES {
            let number = part_of_bone(bone);
            let part = parts[number];
            let straight = go(middle, front, HEAD - PART_LENGTH * number as f32);
            for i in [bone * 2, bone * 2 + 1].map(|i| i as u32 * 12) {
                let [x, y]: [f32; 2] = self.mem.floats(bones + i);
                self.mem.set_floats(bones + i, &turn([x, y], front, part.front));

                let [x, y, z]: [f32; 3] = self.mem.floats(joints + i);
                let [x, y] = turn(way(straight, [x, y]), front, part.front);
                let z = if number == 0 { z } else { z + slopes[number] };
                self.mem.set_floats(joints + i, &[part.place[X] + x, part.place[Y] + y, z]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORTH: [f32; 2] = [0.0, 1.0];
    const EAST: [f32; 2] = [1.0, 0.0];

    fn is_close(a: [f32; 2], b: [f32; 2]) -> bool {
        length(way(a, b)) < 0.1
    }

    #[test]
    fn a_new_one_is_straight() {
        let trail = Trail::new([1.0, 2.0], NORTH);
        for (i, part) in trail.parts(NORTH).iter().enumerate() {
            assert!(is_close(part.place, [1.0, 2.0 + HEAD - PART_LENGTH * i as f32]), "{i}: {part:?}");
            assert!(is_close(part.front, NORTH), "{i}: {part:?}");
        }
    }

    #[test]
    fn the_body_goes_where_the_head_was() {
        // To the north, and then to the east
        let mut trail = Trail::new([0.0, 0.0], NORTH);
        for i in 0..20 {
            trail.walk([0.0, i as f32 * 0.1], NORTH);
        }
        let corner = go([0.0, 1.9], NORTH, HEAD);
        // The middle is behind the head, which goes on from the corner
        for i in 0..25 {
            let head = go(corner, EAST, i as f32 * 0.1);
            trail.walk(go(head, EAST, -HEAD), EAST);
        }
        let parts = trail.parts(EAST);
        assert!(is_close(parts[0].place, go(corner, EAST, 2.4)) && is_close(parts[0].front, EAST));
        assert!(is_close(parts[2].place, go(corner, EAST, 2.4 - 2.0 * PART_LENGTH)));
        let tail = parts[PARTS - 1];
        let rest = PART_LENGTH * 7.0 - 2.4;
        assert!(is_close(tail.place, go(corner, NORTH, -rest)) && is_close(tail.front, NORTH), "{tail:?}");
    }

    #[test]
    fn it_does_not_stretch() {
        let mut trail = Trail::new([0.0, 0.0], NORTH);
        for i in 0..400 {
            let angle = i as f32 * 0.02;
            let front = [angle.sin(), angle.cos()];
            trail.walk([-3.0 * angle.cos(), 3.0 * angle.sin()], front);
            for two in trail.parts(front).windows(2) {
                let distance = length(way(two[0].place, two[1].place));
                assert!(distance < PART_LENGTH + 0.01 && distance > PART_LENGTH * 0.3, "{i}: {distance}");
            }
        }
        assert_eq!(trail.points.len(), MAX_POINTS);
    }

    #[test]
    fn it_is_straight_again_after_a_jump() {
        let mut trail = Trail::new([0.0, 0.0], NORTH);
        trail.walk([50.0, 0.0], EAST);
        assert!(is_close(trail.parts(EAST)[7].place, [50.0 + HEAD - PART_LENGTH * 7.0, 0.0]));
    }

    #[test]
    fn turning_keeps_what_is_on_the_right() {
        assert!(is_close(turn([1.0, 0.0], NORTH, EAST), [0.0, -1.0]));
        assert!(is_close(turn([0.0, 1.0], NORTH, EAST), [1.0, 0.0]));
    }

    #[test]
    fn feelers_belong_to_the_head() {
        assert_eq!([0, 1, 7, 8, 56, 57, 60].map(part_of_bone), [0, 0, 0, 1, 7, 0, 0]);
    }
}
