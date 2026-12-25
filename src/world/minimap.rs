// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The small map that's always there while playing.  The script `WMINIMAP` has its window.
//!
//! It shows the same rooms as the big one, but north is always up.  There are marks for the doors of the current room,
//! and an arrow for each player, which points to where the camera looks.

use crate::prelude::*;

/// Where the right side of the screen is when north is up.
const NORTH_UP: [f32; 2] = [-1.0, 0.0];
const INK: [u8; 4] = [20, 16, 24, 255];
const DOOR_COLOR: [u8; 4] = [200, 160, 0, 255];
const PLAYER_COLORS: [[u8; 4]; MAX_LOCAL_PLAYER as usize] =
    [[255, 80, 73, 255], [94, 209, 255, 255], [94, 239, 117, 255], [246, 104, 236, 255]];
/// How far the dark line around a room goes
const LINE: f32 = 4.0;

type Point = [f32; 2];

/// Up on the screen is away from the camera, and that's a quarter of a turn from its right side.
fn camera_forward([x, y]: Point) -> Point {
    let length = (x * x + y * y).sqrt();
    if length == 0.0 {
        [0.0, 1.0]
    } else {
        [y / length, -x / length]
    }
}

/// The corners of an arrow that starts at a place.  The dark one behind it is a bit larger.
fn arrow([x, y]: Point, [dx, dy]: Point, is_line: bool) -> [Point; 4] {
    let [length, width, back] = if is_line { [36.0, 15.0, 8.0] } else { [30.0, 10.5, 4.5] };
    let at = |along: f32, aside: f32| [x + dx * along - dy * aside, y + dy * along + dx * aside];
    [at(length, 0.0), at(-back, width), at(1.0, 0.0), at(-back, -width)]
}

fn diamond([x, y]: Point, size: f32) -> [Point; 4] {
    [[x, y + size], [x - size, y], [x, y - size], [x + size, y]]
}

impl Game {
    /// Draws the rooms that `map_automap_prime` found.
    pub fn minimap_draw(&mut self) {
        display_texture_off();
        display_zbuffer_off();
        for i in 0..self.map.num_automap_room as usize {
            self.draw_room_line(self.map.automap_room_list[i]);
        }
        let current = self.map.map_current_room;
        // The icon of the current room would be below the arrows
        self.map_automap_draw(NORTH_UP, Some(current));
        if current < self.map.num_map_room {
            display_texture_off();
            display_zbuffer_off();
            for door in self.map_room_doors(current) {
                self.draw_mark(INK, diamond(door, 9.0));
                self.draw_mark(DOOR_COLOR, diamond(door, 5.0));
            }
            self.draw_players(self.map_room_place(current));
            display_texture_on();
            display_zbuffer_on();
        }
    }

    /// Makes a room larger on all sides, so that it can be seen on any ground.
    fn draw_room_line(&mut self, room: u16) {
        let [x, y] = self.map_room_place(room);
        let data = MAP_ROOM_DATA + room as u32 * 40;
        let file = self.model_slot_get_ptr(data);
        let rotation = self.mem.u16(data + 8);
        for [add_x, add_y] in diamond([0.0, 0.0], LINE) {
            self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&INK);
            self.room_draw_srf(x + add_x, y + add_y, 0.0, file, COLOR_TEMP, rotation, ROOM_MODE_MINIMAP);
        }
    }

    fn draw_players(&mut self, [room_x, room_y]: Point) {
        for (player, color) in PLAYER_COLORS.into_iter().enumerate() {
            let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
            if number >= MAX_CHARACTER || self.object.main_character_on[number as usize] == 0 {
                continue;
            }
            let ch = Character::nth(number as u32);
            let place = [room_x + self.mem.get(ch.x()), room_y + self.mem.get(ch.y())];
            let forward = camera_forward(self.player_side(player));
            self.draw_mark(INK, arrow(place, forward, true));
            self.draw_mark(color, arrow(place, forward, false));
        }
    }

    fn draw_mark(&mut self, color: [u8; 4], corners: [Point; 4]) {
        self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&color);
        self.display_color(COLOR_TEMP);
        display_start_fan();
        for [x, y] in corners {
            display_vertex_xy(x, y);
        }
        display_end();
    }

    /// Where a room is on the map.  Things in the room use the same distances.
    fn map_room_place(&self, room: u16) -> Point {
        let data = MAP_ROOM_DATA + room as u32 * 40;
        [4, 6].map(|field| (self.mem.u16(data + field) as f32 - 32768.0) * 10.0)
    }

    /// Where the doors of a room are on the map.
    fn map_room_doors(&mut self, room: u16) -> Vec<Point> {
        let data = MAP_ROOM_DATA + room as u32 * 40;
        let file = self.model_slot_get_ptr(data);
        let rotation = self.mem.u16(data + 8);
        let [x, y] = self.map_room_place(room);
        let stack = self.mem.enter();
        let place = self.mem.alloca(12);
        let door = self.mem.alloca(12);
        self.mem.set_floats(place, &[x, y, 0.0]);
        let mut doors = vec![];
        for i in 0..5 {
            let next_room = self.mem.u16(data + 14 + i * 2);
            let wall = self.mem[data + 24 + i] as u16;
            if next_room < self.map.num_map_room && self.room_find_wall_center(file, rotation, wall, door, place, 0.0) {
                doors.push([self.mem.f32(door), self.mem.f32(door + 4)]);
            }
        }
        self.mem.leave(stack);
        doors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn north_is_up_when_the_camera_looks_there() {
        assert_eq!(camera_forward(NORTH_UP), [0.0, 1.0]);
        // Turned to the right
        assert_eq!(camera_forward([0.0, 2.0]), [1.0, 0.0]);
    }

    #[test]
    fn arrows_begin_at_the_player_and_go_forward() {
        let [tip, left, start, right] = arrow([100.0, 50.0], [1.0, 0.0], false);
        assert_eq!((tip, start), ([130.0, 50.0], [101.0, 50.0]));
        assert_eq!((left, right), ([95.5, 60.5], [95.5, 39.5]));
        let line = arrow([100.0, 50.0], [1.0, 0.0], true);
        assert!(line[0][0] > tip[0] && line[1][1] > left[1] && line[3][1] < right[1]);
    }
}
