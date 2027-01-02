// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The screen of two or more local players, with a part for each of them.
//!
//! The game goes on only once, and everybody stays in the same room.  Only the drawing happens for each player, with a
//! camera of their own.  The camera for everybody together still follows the group: sounds, saved games and scripts
//! ask it.
//!
//! While something is drawn in the part of a player, `display` and `input` have the size of that part and the mouse
//! in it.  So what draws doesn't have to know about this.

use super::camera::{Camera, Goal};
use crate::prelude::*;

/// Less than this, in pixels, isn't enough to play.
const LEAST_SIZE: [i32; 2] = [150, 120];
const LINE_COLORS: [[u8; 4]; 2] = [[10, 2, 6, 255], [122, 77, 18, 255]];
const UNUSED_COLOR: [u8; 4] = [10, 6, 8, 255];
/// How far a camera can be when a player gets a part
const FIRST_DISTANCE: f32 = 50.0;
/// Half of what the usual screen shows from top to bottom, see `display_set_lens`
const USUAL_LENS: f32 = 0.3;

/// Pixels, from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Area {
    fn has(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x as f32 && y >= self.y as f32 && x < (self.x + self.w) as f32 && y < (self.y + self.h) as f32
    }

    /// How large it is for what's drawn there.  Letters in a small part are a bit smaller than on the whole screen,
    /// but not as much as the part is.
    fn virtual_size(&self, screen_height: i32) -> [f32; 2] {
        let part = self.h as f32 / screen_height as f32;
        let height = if part < 0.75 { 400.0 * part } else { 300.0 };
        [height * self.w as f32 / self.h as f32, height]
    }

    /// Narrow parts see more to all sides.
    fn lens(&self) -> [f32; 2] {
        let shape = self.w as f32 / self.h as f32;
        let height = USUAL_LENS * (1.1 / shape).clamp(1.0, 1.25);
        [height * shape, height]
    }
}

/// The part of a player.  Two are side by side, and more are in the corners.  Nothing is between them, also if the
/// size of the screen is an odd number.
fn part(count: usize, number: usize, [w, h]: [i32; 2]) -> Area {
    let (left, top) = (w / 2, h / 2);
    let (x, w) = if number & 1 == 0 { (0, left) } else { (left, w - left) };
    match (count, number) {
        (..=2, _) => Area { x, y: 0, w, h },
        (_, 0 | 1) => Area { x, y: 0, w, h: top },
        _ => Area { x, y: top, w, h: h - top },
    }
}

fn is_large_enough(count: usize, size: [i32; 2]) -> bool {
    (0..count).map(|number| part(count, number, size)).all(|area| area.w >= LEAST_SIZE[X] && area.h >= LEAST_SIZE[Y])
}

struct View {
    player: usize,
    camera: Camera,
}

/// The whole screen, while something is drawn in a part of it.
#[derive(Clone, Copy)]
struct Whole {
    area: Area,
    virtual_size: [f32; 2],
    mouse: [f32; 2],
    mouse_last: [f32; 2],
}

#[derive(Default)]
pub struct SplitState {
    /// What the players have chosen
    pub is_wanted: bool,
    /// In the order of the players.  Empty while everybody shares the screen.
    views: Vec<View>,
    /// The player whose part is drawn now
    pub shown: Option<usize>,
    whole: Option<Whole>,
    /// The size of the letters before a window changed it for a player
    scale_before: Option<f32>,
    /// The last actual world projection, per mouse profile owner.
    cursor_projection: [Option<super::cursor_ray::Projection>; 4],
    /// Whose camera the mouse moves, since the button was pressed
    pub mouse_camera: Option<usize>,
}

impl SplitState {
    pub fn is_on(&self) -> bool {
        !self.views.is_empty()
    }

    fn number(&self, player: usize) -> Option<usize> {
        self.views.iter().position(|view| view.player == player)
    }

    pub fn cameras(&mut self) -> impl Iterator<Item = &mut Camera> {
        self.views.iter_mut().map(|view| &mut view.camera)
    }
}

/// What will be drawn in a part.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    World,
    Windows,
}

impl Game {
    // ---- who has a part

    /// The players with a character.  Those who are defeated keep theirs.
    pub fn split_players(&self) -> Vec<usize> {
        let has_character = |player: &usize| {
            self.input.player_device_type[*player] != 0
                && self.mem.u16(LOCAL_PLAYER_CHARACTER + *player as u32 * 2) < MAX_CHARACTER
        };
        (0..MAX_LOCAL_PLAYER as usize).filter(has_character).collect()
    }

    /// Whether there's more than one player, and enough space for all of them.
    fn can_split(&self, players: &[usize]) -> bool {
        let area = self.whole_area();
        players.len() > 1 && is_large_enough(players.len(), [area.w, area.h])
    }

    /// Gives everybody a part, or the whole screen to all of them.  Cameras that are there stay as they are.
    pub fn split_update(&mut self) {
        let mut players = self.split_players();
        if !self.split.is_wanted || !self.engine.play_game_active || !self.can_split(&players) {
            players.clear();
        }
        if players.iter().eq(self.split.views.iter().map(|view| &view.player)) {
            return;
        }
        let shared = self.shared_camera();
        let mut views = std::mem::take(&mut self.split.views);
        for player in players {
            let view = match views.iter().position(|view| view.player == player) {
                Some(number) => views.swap_remove(number),
                None => {
                    let camera = Camera {
                        turn_add: [0; 2],
                        distance: shared.distance.min(FIRST_DISTANCE),
                        target: self.player_goal(player).map_or(shared.target, |goal| goal.place),
                        ..shared
                    };
                    View { player, camera }
                }
            };
            self.split.views.push(view);
        }
    }

    // ---- the cameras

    /// What the camera of a player shows, while the character is there.
    fn player_goal(&self, player: usize) -> Option<Goal> {
        let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
        if number >= MAX_CHARACTER || self.object.main_character_on[number as usize] == 0 {
            return None;
        }
        let ch = Character::nth(number as u32);
        let is_riding = self.mem.get(ch.mount()) < MAX_CHARACTER;
        Some(Goal {
            place: [self.mem.get(ch.x()), self.mem.get(ch.y()), self.mem.get(ch.z()) + 4.0],
            extra_distance: if is_riding { 20.0 } else { 0.0 },
        })
    }

    /// The cameras of the players follow them, like the one for everybody does.
    pub fn split_follow(&mut self, frames: u16, weights: [f32; 2], shake: Option<[f32; 3]>) {
        for number in 0..self.split.views.len() {
            let goal = self.player_goal(self.split.views[number].player);
            let camera = &mut self.split.views[number].camera;
            let goal = goal.unwrap_or(Goal { place: camera.target, extra_distance: 0.0 });
            camera.follow(goal, frames, weights);
            if let Some(offset) = shake {
                camera.shake(offset);
            }
        }
    }

    /// Changes the camera of a player, or the one for everybody.
    pub fn change_camera(&mut self, player: Option<usize>, change: impl FnOnce(&mut Camera)) {
        match player.and_then(|player| self.split.number(player)) {
            Some(number) => change(&mut self.split.views[number].camera),
            None => {
                let mut camera = self.shared_camera();
                change(&mut camera);
                self.set_shared_camera(&camera);
            }
        }
    }

    /// Where the right side of the screen is for a player, seen from above.
    pub fn player_side(&self, player: usize) -> [f32; 2] {
        match self.split.number(player) {
            Some(number) => self.split.views[number].camera.side(),
            None => self.display.map_side_xy,
        }
    }

    /// Whose camera the keyboard and the mouse move: that of the player who has the keyboard, or else the one
    /// that the mouse is in.
    pub fn mouse_camera_player(&self) -> Option<usize> {
        let views = &self.split.views;
        let has_keyboard = |view: &&View| self.input.player_device_type[view.player] == PLAYER_DEVICE_KEYBOARD;
        let mouse = self.whole_pixel([self.input.mouse_x, self.input.mouse_y]);
        let is_there = |number: &usize| self.view_area(*number).has(mouse);
        let below = || (0..views.len()).find(is_there).map(|number| &views[number]);
        views.iter().find(has_keyboard).or_else(below).map(|view| view.player)
    }

    /// Called only when drawing the actual world, before other objects change its matrices.
    pub(crate) fn capture_cursor_projection(&mut self) {
        let Some(player) = self.input.mouse_keyboard_profile.iter().position(|active| *active) else { return };
        if self.split.is_on() && self.split.shown != Some(player) {
            return;
        }
        let matrix: [f32; 16] = self.mem.floats(ONSCREEN_MATRIX);
        self.split.cursor_projection[player] = super::cursor_ray::Projection::new(
            matrix,
            self.map.map_current_room,
            self.split.shown,
            [self.display.virtual_x, self.display.virtual_y],
        );
    }

    /// Ground under the mouse in the image the player actually saw. This doesn't
    /// change any movement or interaction target by itself.
    pub fn mouse_floor_target(&self, player: usize) -> Option<[f32; 2]> {
        if self.network.has_remote_slot(player){return self.network_remote_pointer(player);}
        if !self.input.mouse_keyboard_profile[player] || self.input.mouse_camera_active
            || self.input.mouse_last_object != NULL || self.common.roombuffer == NULL
            || self.input.input_active != 0 || self.input.global_block_keyboard_timer != 0
        {
            return None;
        }
        let (size, point) = self.player_screen(player);
        let shown = self.split.number(player).map(|_| player);
        let projection = self.split.cursor_projection[player].as_ref()?;
        if !projection.matches(self.map.map_current_room, shown, size) {
            return None;
        }
        let ray = projection.ray(point)?;
        ray.first_floor(|x, y| {
            use crate::world::room::{ROOM_HEIGHTMAP_SIZE, ROOM_HEIGHTMAP_PRECISION, ROOM_PIT_LOW_LEVEL};
            // Native heightmap indexing wraps, so exclude out-of-map coordinates explicitly.
            let half = ROOM_HEIGHTMAP_SIZE as f32 / (2.0 * ROOM_HEIGHTMAP_PRECISION);
            if x.abs() >= half - 1.0 || y.abs() >= half - 1.0 {
                return None;
            }
            let z = self.room_heightmap_height(self.common.roombuffer, x, y);
            // The heightmap sentinel is 32767 (~80 feet); it represents no terrain.
            (z.is_finite() && (ROOM_PIT_LOW_LEVEL..79.9).contains(&z)).then_some(z)
        })
    }

    // ---- places

    fn whole_area(&self) -> Area {
        let now = Area { x: 0, y: 0, w: self.display.screen_x, h: self.display.screen_y };
        self.split.whole.map_or(now, |whole| whole.area)
    }

    fn whole_virtual_size(&self) -> [f32; 2] {
        self.split.whole.map_or([self.display.virtual_x, self.display.virtual_y], |whole| whole.virtual_size)
    }

    fn view_area(&self, number: usize) -> Area {
        let whole = self.whole_area();
        part(self.split.views.len(), number, [whole.w, whole.h])
    }

    fn whole_pixel(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (area, [w, h]) = (self.whole_area(), self.whole_virtual_size());
        [x * area.w as f32 / w, y * area.h as f32 / h]
    }

    /// Where a place of the whole screen is in a part.
    fn place_in_view(&self, number: usize, place: [f32; 2]) -> [f32; 2] {
        let area = self.view_area(number);
        let [w, h] = area.virtual_size(self.whole_area().h);
        let [x, y] = self.whole_pixel(place);
        [(x - area.x as f32) * w / area.w as f32, (y - area.y as f32) * h / area.h as f32]
    }

    /// Where a place in the part of a player is on the whole screen.
    pub fn place_on_screen(&self, player: Option<usize>, [x, y]: [f32; 2]) -> [f32; 2] {
        let Some(number) = player.and_then(|player| self.split.number(player)) else { return [x, y] };
        let (area, whole) = (self.view_area(number), self.whole_area());
        let ([w, h], [whole_w, whole_h]) = (area.virtual_size(whole.h), self.whole_virtual_size());
        [
            (x * area.w as f32 / w + area.x as f32) * whole_w / whole.w as f32,
            (y * area.h as f32 / h + area.y as f32) * whole_h / whole.h as f32,
        ]
    }

    /// The size of what a player sees, and the mouse there.
    pub fn player_screen(&self, player: usize) -> ([f32; 2], [f32; 2]) {
        let whole_mouse = self.split.whole.map_or([self.input.mouse_x, self.input.mouse_y], |whole| whole.mouse);
        match self.split.number(player) {
            Some(number) => {
                let size = self.view_area(number).virtual_size(self.whole_area().h);
                (size, self.place_in_view(number, whole_mouse))
            }
            None => (self.whole_virtual_size(), whole_mouse),
        }
    }

    // ---- drawing in a part

    /// Draws in the part of a player from now on, or on the whole screen if there's none.
    fn enter_view(&mut self, player: usize, kind: Kind) -> bool {
        self.leave_view();
        let Some(number) = self.split.number(player) else { return false };
        let (area, screen) = (self.view_area(number), self.whole_area());
        let whole = Whole {
            area: screen,
            virtual_size: [self.display.virtual_x, self.display.virtual_y],
            mouse: [self.input.mouse_x, self.input.mouse_y],
            mouse_last: [self.input.mouse_last_x, self.input.mouse_last_y],
        };
        self.input.mouse_is_elsewhere = !area.has(self.whole_pixel(whole.mouse));
        [self.input.mouse_x, self.input.mouse_y] = self.place_in_view(number, whole.mouse);
        [self.input.mouse_last_x, self.input.mouse_last_y] = self.place_in_view(number, whole.mouse_last);
        self.split.shown = Some(player);
        self.split.whole = Some(whole);

        let size = area.virtual_size(screen.h);
        let lens = if kind == Kind::World { area.lens() } else { size.map(|side| side / 1000.0) };
        self.display.screen_left = area.x;
        self.display.screen_bottom = screen.h - area.y - area.h;
        (self.display.screen_x, self.display.screen_y) = (area.w, area.h);
        [self.display.virtual_x, self.display.virtual_y] = size;
        self.display_set_lens(lens);
        true
    }

    /// Draws on the whole screen again.
    pub fn leave_view(&mut self) {
        let Some(whole) = self.split.whole.take() else { return };
        self.split.shown = None;
        self.input.mouse_is_elsewhere = false;
        [self.input.mouse_x, self.input.mouse_y] = whole.mouse;
        [self.input.mouse_last_x, self.input.mouse_last_y] = whole.mouse_last;
        (self.display.screen_left, self.display.screen_bottom) = (0, 0);
        (self.display.screen_x, self.display.screen_y) = (whole.area.w, whole.area.h);
        [self.display.virtual_x, self.display.virtual_y] = whole.virtual_size;
        self.display_set_lens(whole.virtual_size.map(|side| side / 1000.0));
    }

    /// Windows from now on are in the part of a player, or on the whole screen.
    pub fn enter_window_view(&mut self, player: Option<usize>) {
        let was_whole = self.split.whole.is_none();
        let is_whole = !player.is_some_and(|player| self.enter_view(player, Kind::Windows));
        if is_whole {
            self.leave_view();
        }
        if !(was_whole && is_whole) {
            self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        }
    }

    /// After the script of a window.
    pub fn end_window_view(&mut self) {
        self.enter_window_view(None);
        if let Some(scale) = self.split.scale_before.take() {
            self.script.script_window_scale = scale;
        }
    }

    /// Draws the room for each player.
    pub fn draw_views(&mut self) {
        self.begin_split_pose_cache();
        let shared = self.shared_camera();
        for number in 0..self.split.views.len() {
            let View { player, camera } = self.split.views[number];
            self.enter_view(player, Kind::World);
            self.display_look_from(&camera);
            self.see_through_from(camera.side());
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            // Nothing moves until all of them have seen it
            self.volume.is_same_moment = number > 0;
            self.draw_world();
            self.leave_view();
        }
        self.finish_split_pose_cache();
        self.volume.is_same_moment = false;
        self.see_through_from(self.display.map_side_xy);
        self.display_look_from(&shared);
        self.draw_split_lines();
    }

    fn draw_split_lines(&mut self) {
        let ([w, h], count) = (self.whole_virtual_size(), self.split.views.len());
        let [x, y] = {
            let last = self.view_area(count - 1);
            let area = self.whole_area();
            let left = if count == 3 { area.w / 2 } else { last.x };
            [left as f32 * w / area.w as f32, last.y as f32 * h / area.h as f32]
        };
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_off();
        display_blend_off();
        if count == 3 {
            self.display_rectangle(UNUSED_COLOR, [x, y, w, h]);
        }
        let pixel = h / self.whole_area().h as f32;
        let thick = if self.whole_area().h < 1000 { 2.0 } else { 3.0 } * pixel;
        for (color, thick) in LINE_COLORS.into_iter().zip([thick, thick * 0.5]) {
            self.display_rectangle(color, [x - thick, 0.0, x + thick, h]);
            if count > 2 {
                self.display_rectangle(color, [0.0, y - thick, w, y + thick]);
            }
        }
        display_texture_on();
        display_zbuffer_on();
    }
}

// ---- what the scripts ask for

const VIEW_PLAYER: i32 = 0;
const VIEW_IS_SPLIT: i32 = 1;
const VIEW_WANTED: i32 = 2;
const VIEW_POSSIBLE: i32 = 3;

impl Game {
    /// `VIEW_PLAYER` puts what the window draws from now on in the part of a player, and other numbers are for
    /// the whole screen.  The size of the letters is only for this window then.
    pub fn view_set(&mut self, what: i32, value: i32) {
        match what {
            VIEW_PLAYER => {
                self.split.scale_before.get_or_insert(self.script.script_window_scale);
                self.enter_window_view(usize::try_from(value).ok());
            }
            VIEW_WANTED => self.split.is_wanted = value != 0,
            _ => log!("ERROR:  A script wanted to change {what} of the views"),
        }
    }

    pub fn view_get(&self, what: i32) -> i32 {
        match what {
            VIEW_PLAYER => self.split.shown.is_some() as i32,
            VIEW_IS_SPLIT => self.split.is_on() as i32,
            VIEW_WANTED => self.split.is_wanted as i32,
            VIEW_POSSIBLE => self.can_split(&self.split_players()) as i32,
            _ => 0,
        }
    }

    /// Turns all cameras, so that this is where the one for everybody looks.
    pub fn turn_cameras(&mut self, turn: u16) {
        let by = turn.wrapping_sub(self.mem.u16(CAMERA_ROTATION_XY));
        self.network_note_room_camera_turn(by);
        self.mem.set_u16(CAMERA_ROTATION_XY, turn);
        for camera in self.split.cameras() {
            camera.turn[X] = camera.turn[X].wrapping_add(by);
        }
    }

    /// The least distance that any player wants.
    pub fn cameras_distance(&self) -> f32 {
        let distances = self.split.views.iter().map(|view| view.camera.wanted_distance);
        distances.reduce(f32::min).unwrap_or(self.display.camera_to_distance)
    }

    /// Nobody is nearer than this for now.  The camera for everybody goes there.
    pub fn set_cameras_distance(&mut self, distance: f32) {
        let distance = distance.clamp(MIN_CAMERA_DISTANCE, MAX_CAMERA_DISTANCE);
        self.display.camera_to_distance = distance;
        for camera in self.split.cameras() {
            camera.wanted_distance = camera.wanted_distance.max(distance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    const SIZES: [[i32; 2]; 4] = [[1024, 768], [1366, 768], [641, 481], [1921, 1081]];

    #[test]
    fn every_pixel_is_in_one_part() {
        for [w, h] in SIZES {
            for count in 2..=4 {
                let parts: Vec<Area> = (0..count).map(|number| part(count, number, [w, h])).collect();
                for (x, y) in
                    (0..w).step_by(5).chain([w - 1]).flat_map(|x| [0, h / 2 - 1, h / 2, h - 1].map(|y| (x, y)))
                {
                    let owners = parts.iter().filter(|area| area.has([x as f32, y as f32])).count();
                    // Three players leave a corner
                    let is_unused = count == 3 && x >= w / 2 && y >= h / 2;
                    assert_eq!(owners, !is_unused as usize, "{count} players, {x} {y} of {w} {h}");
                }
            }
        }
    }

    #[test]
    fn nothing_is_stretched() {
        for size in SIZES {
            for (count, number) in [(2, 0), (2, 1), (3, 2), (4, 3)] {
                let area = part(count, number, size);
                let shape = area.w as f32 / area.h as f32;
                for [w, h] in [area.virtual_size(size[Y]), area.lens()] {
                    assert!((w / h - shape).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn small_screens_are_for_everybody_together() {
        assert!(is_large_enough(4, [320, 240]));
        assert!(!is_large_enough(4, [320, 200]));
        assert!(is_large_enough(2, [320, 200]));
        assert!(!is_large_enough(2, [298, 600]));
    }

    /// A room with some local players, each one 10 feet from the next, on a split screen.
    fn split_room(count: usize) -> (TestRoom, Vec<Character>) {
        let mut room = TestRoom::new();
        let players: Vec<Character> =
            (0..count).map(|player| room.spawn("CPLAYER", [player as f32 * 10.0, 0.0], TEAM_GOOD, 0)).collect();
        for (player, ch) in players.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2, ch.number());
            room.input.player_device_type[player] = PLAYER_DEVICE_KEYBOARD + player as u8;
        }
        (room.display.screen_x, room.display.screen_y) = (1024, 768);
        [room.display.virtual_x, room.display.virtual_y] = [400.0, 300.0];
        room.engine.play_game_active = true;
        room.split.is_wanted = true;
        room.split_update();
        (room, players)
    }

    #[test]
    fn dense_forest_stays_on_the_card_for_everybody() {
        for number in [1, 2, 4] {
            let (mut room, _) = split_room(number);
            let [forest, walls] = [room.file("JUNGLE09", SDF_FILE_IS_SRF), room.file("WALLSET0", SDF_FILE_IS_DDD)];
            room.map_enter_room(forest, walls, -1);
            room.platform.set_test_gpu_renderer(true);
            room.split_update();
            assert_eq!(room.split.is_on(), number > 1);
            assert!(room.uses_resident_forest());
            room.platform.set_test_gpu_renderer(false);
            assert!(!room.uses_resident_forest());
        }
    }

    #[test]
    fn only_those_who_play_get_a_part() {
        let (mut room, _) = split_room(3);
        assert_eq!(room.split.views.iter().map(|view| view.player).collect::<Vec<_>>(), [0, 1, 2]);

        // Cameras stay as they are when somebody else goes
        room.change_camera(Some(2), |camera| camera.turn[X] = 1234);
        room.input.player_device_type[1] = 0;
        room.split_update();
        assert_eq!(room.split.views.iter().map(|view| view.player).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(room.split.views[1].camera.turn[X], 1234);

        // One player alone doesn't need it
        room.input.player_device_type[2] = 0;
        room.split_update();
        assert!(!room.split.is_on());
        assert_eq!(room.view_get(VIEW_POSSIBLE), 0);
    }

    #[test]
    fn it_can_be_turned_off_and_on() {
        let (mut room, _) = split_room(2);
        room.view_set(VIEW_WANTED, 0);
        room.split_update();
        assert_eq!([VIEW_IS_SPLIT, VIEW_WANTED, VIEW_POSSIBLE].map(|what| room.view_get(what)), [0, 0, 1]);
        room.view_set(VIEW_WANTED, 1);
        room.split_update();
        assert_eq!([VIEW_IS_SPLIT, VIEW_WANTED, VIEW_POSSIBLE].map(|what| room.view_get(what)), [1, 1, 1]);
    }

    #[test]
    fn defeated_players_keep_their_part_and_what_it_shows() {
        let (mut room, players) = split_room(2);
        room.split_follow(60, [0.9, 0.9], None);
        let before = room.split.views[1].camera.target;
        room.object.main_character_on[players[1].number() as usize] = 0;
        room.split_update();
        room.split_follow(1, [0.9, 0.9], None);
        assert_eq!(room.split.views.len(), 2);
        let after = room.split.views[1].camera.target;
        assert!((0..3).all(|i| (before[i] - after[i]).abs() < 0.01), "{before:?} {after:?}");
    }

    #[test]
    fn cameras_follow_their_player() {
        let (mut room, players) = split_room(2);
        for (number, ch) in players.iter().enumerate() {
            let x = room.mem.get(ch.x()) + 20.0;
            room.mem.set(ch.x(), x);
            room.split_follow(200, [0.9, 0.9], None);
            assert!((room.split.views[number].camera.target[X] - x).abs() < 0.5);
        }
    }

    /// Walking uses `player_side`, so it has to be what the screen shows.
    #[test]
    fn right_is_the_right_side_of_the_screen() {
        let (mut room, _) = split_room(2);
        for turn in [0, 9000, 30000, 51000] {
            room.change_camera(Some(1), |camera| camera.turn[X] = turn);
            let camera = room.split.views[1].camera;
            room.display_look_from(&camera);
            let [x, y, _] = room.display.camera_side_xyz;
            let length = x.hypot(y);
            let [side_x, side_y] = room.player_side(1);
            assert!((x / length - side_x).abs() < 0.01 && (y / length - side_y).abs() < 0.01, "at {turn}");
        }
        // The other one still looks where it did
        assert_ne!(room.player_side(0), room.player_side(1));
    }

    #[test]
    fn the_mouse_is_only_in_one_part() {
        let (mut room, _) = split_room(4);
        // In the middle of the part of the last player
        [room.input.mouse_x, room.input.mouse_y] = [300.0, 225.0];
        for player in 0..4 {
            room.enter_window_view(Some(player));
            assert_eq!(room.input.mouse_is_elsewhere, player != 3);
            assert_eq!(room.view_get(VIEW_PLAYER), 1);
        }
        let middle = [room.display.virtual_x * 0.5, room.display.virtual_y * 0.5];
        assert_eq!([room.input.mouse_x, room.input.mouse_y], middle);
        assert_eq!(room.place_on_screen(Some(3), middle), [300.0, 225.0]);

        // And everything is like before after the window
        room.end_window_view();
        assert_eq!([room.input.mouse_x, room.input.mouse_y], [300.0, 225.0]);
        assert_eq!([room.display.virtual_x, room.display.virtual_y], [400.0, 300.0]);
        assert_eq!([room.display.screen_x, room.display.screen_y], [1024, 768]);
        assert!(!room.input.mouse_is_elsewhere && room.view_get(VIEW_PLAYER) == 0);
    }

    #[test]
    fn letters_of_a_window_dont_change_the_others() {
        let (mut room, _) = split_room(2);
        let before = room.script.script_window_scale;
        room.view_set(VIEW_PLAYER, 1);
        room.script.script_window_scale = before - 1000.0;
        room.end_window_view();
        assert_eq!(room.script.script_window_scale, before);
    }

    #[test]
    fn cursor_projection_uses_owner_view_and_native_heightmap() {
        let (mut room, _) = split_room(2);
        room.input.mouse_keyboard_profile[0] = true;
        room.set_floor(0.0, |x, y| x.abs() < 10.0 && y.abs() < 10.0);
        let matrix = [
            0.1, 0., 0., 0., 0., 0.1, 0., 0., 0., 0., -0.1, 0., 0., 0., 0., 1.,
        ];
        // Capture a known projection in the first player's real virtual viewport.
        room.enter_view(0, Kind::World);
        room.mem.set_floats(ONSCREEN_MATRIX, &matrix);
        room.capture_cursor_projection();
        room.leave_view();
        room.input.mouse_x = 100.0;
        room.input.mouse_y = 150.0;
        let target = room.mouse_floor_target(0).unwrap();
        assert!(target[0].abs() < 0.01 && target[1].abs() < 0.01);
        assert!(room.mouse_floor_target(1).is_none(), "pad player can't use mouse projection");
        room.input.mouse_x = 300.0;
        assert!(room.mouse_floor_target(0).is_none(), "other viewport can't select a place");
        room.input.mouse_x = 100.0;
        room.input.mouse_last_object = 10;
        assert!(room.mouse_floor_target(0).is_none(), "UI can't aim");
        room.input.mouse_last_object = NULL;
        room.split.is_wanted = false;
        room.split_update();
        assert!(room.mouse_floor_target(0).is_none(), "reject prior split projection");
        room.mem.set_floats(ONSCREEN_MATRIX, &matrix);
        room.capture_cursor_projection();
        room.input.mouse_x = 300.0;
        let target = room.mouse_floor_target(0).unwrap();
        assert!((target[0] - 5.0).abs() < 0.01 && target[1].abs() < 0.01);
    }

    /// Actual native GL projection and the original ARENA000 heightmap, not synthetic inverse matrices.
    #[test]
    fn cursor_projection_native_shared_split_round_trip() {
        let (mut room, _) = split_room(2);
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/cursor-native");
        std::fs::create_dir_all(&out).unwrap();
        let input = out.join("input.txt");
        let frames = out.join("frames.txt");
        std::fs::write(&input, "seed 19\n999 end\n").unwrap();
        crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        assert!(room.display_setup((1024, 768), false));
        assert!(!room.platform.uses_gpu_renderer());
        crate::playtest::stop_recording_for_benchmark();
        gl::skip(false);
        room.input.mouse_keyboard_profile[0] = true;
        // Project known, native arena ground points near the spawn. No heightmap modifications.
        let floor = room.room_heightmap_height(room.common.roombuffer, 0.0, 0.0);
        assert!(floor.is_finite() && floor < 20.0 && floor > -14.0, "arena center: {floor}");
        let camera = Camera { turn: [0, 10000], turn_add: [0; 2], distance: 35.0,
            wanted_distance: 35.0, target: [0.0, 0.0, floor + 3.0] };
        for split in [false, true] {
            room.split.is_wanted = split;
            room.split_update();
            if split {
                assert!(room.enter_view(0, Kind::World));
            }
            room.display_look_from(&camera);
            room.capture_cursor_projection();
            let matrix: [f32; 16] = room.mem.floats(ONSCREEN_MATRIX);
            let size = [room.display.virtual_x, room.display.virtual_y];
            let known: Vec<[f32; 3]> = [[0.0, 0.0], [2.0, 0.0], [-2.0, 0.0]].into_iter()
                .map(|[x, y]| [x, y, room.room_heightmap_height(room.common.roombuffer, x, y)])
                .filter(|p| (p[2] - floor).abs() < 0.25)
                .collect();
            assert!(!known.is_empty());
            room.leave_view();
            for p in known {
                // Same forward projection the renderer uses for character joints.
                let clip: [f32; 4] = std::array::from_fn(|i| {
                    matrix[i] * p[0] + matrix[i + 4] * p[1] + matrix[i + 8] * p[2] + matrix[i + 12]
                });
                assert!(clip[3] > 0.0);
                let local = [
                    (clip[0] / clip[3] + 1.0) * size[0] * 0.5,
                    (1.0 - clip[1] / clip[3]) * size[1] * 0.5,
                ];
                assert!(local[0] >= 0.0 && local[0] < size[0] && local[1] >= 0.0 && local[1] < size[1]);
                let whole = if split { room.place_on_screen(Some(0), local) } else { local };
                [room.input.mouse_x, room.input.mouse_y] = whole;
                let selected = room.mouse_floor_target(0).expect("visible native arena floor");
                let error = (selected[0] - p[0]).hypot(selected[1] - p[1]);
                assert!(error < 0.35, "split={split} chosen={selected:?} expected={p:?} error={error}");
                assert!(room.mouse_floor_target(1).is_none());
            }
            if split {
                room.input.mouse_x = 0.75 * room.display.virtual_x;
                room.input.mouse_y = 0.5 * room.display.virtual_y;
                assert!(room.mouse_floor_target(0).is_none(), "wrong split viewport");
            }
        }
    }

}
