// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Weapons that fly.
//!
//! They're particles, but look like what somebody had in the hand: `SystemSet(SYS_PARTICLEMODEL, ...)`
//! gives a particle that model.  With `PART_SPIN_ON` it turns end over end, like an axe, and without it
//! the tip points to where it flies, like a spear.

use crate::prelude::*;

/// A spear never stands on its tip, not even when it falls beside a wall.
const MAX_PITCH: f32 = 28.0 * PI / 180.0;
/// How much that changes in a frame, so that hitting something doesn't make it jump.
const PITCH_STEP: f32 = 3.0 * PI / 180.0;
/// From the hand to the other end, compared to the tip.
const BACK_LENGTH: f32 = 0.6;
/// Something that lies on the floor is a bit above it, or the floor would hide parts of it.
const ABOVE_FLOOR: f32 = 0.06;

#[derive(Clone, Copy)]
struct Weapon {
    /// The file, the textures and the color, like in the hand
    model: [u32; 6],
    /// Hands make some weapons bigger or smaller, depending on whose they are
    scale: [f32; 3],
    /// Both are angles.  The first one stays what it was at the beginning.
    heading: f32,
    pitch: f32,
}

#[derive(Clone, Default)]
pub struct ThrownState {
    /// Numbers of the particles, and what they look like.  There are only a few at any time.
    weapons: Vec<(u16, Weapon)>,
}

impl ThrownState {
    /// Another particle gets this number.
    pub fn forget(&mut self, particle: u16) {
        self.weapons.retain(|(number, _)| *number != particle);
    }

    #[cfg(test)]
    pub fn is_weapon(&self, particle: u16) -> bool {
        self.get(particle).is_some()
    }

    fn get(&self, particle: u16) -> Option<Weapon> {
        self.weapons.iter().find(|(number, _)| *number == particle).map(|(_, weapon)| *weapon)
    }
}

/// How steep something with this velocity points up or down.
fn flight_pitch([x, y, z]: [f32; 3]) -> f32 {
    z.atan2((x * x + y * y).sqrt()).clamp(-MAX_PITCH, MAX_PITCH)
}

fn pitch_after_a_frame(pitch: f32, velocity: [f32; 3]) -> f32 {
    pitch + (flight_pitch(velocity) - pitch).clamp(-PITCH_STEP, PITCH_STEP)
}

/// Directions of a weapon's side, front and tip.  The angle is 0 when the tip points to the heading, and
/// grows when it goes up.
fn flight_directions(heading: f32, angle: f32) -> [[f32; 3]; 3] {
    let (sin_heading, cos_heading) = heading.sin_cos();
    let (sin, cos) = angle.sin_cos();
    [
        [-sin * cos_heading, -sin * sin_heading, cos],
        [sin_heading, -cos_heading, 0.0],
        [cos * cos_heading, cos * sin_heading, sin],
    ]
}

/// How far its lowest point is below the hand.
fn reach_down(pitch: f32, length: f32, width: f32) -> f32 {
    let end = if pitch < 0.0 { length } else { length * BACK_LENGTH };
    pitch.sin().abs() * end + pitch.cos() * width * 0.5
}

impl Game {
    /// Turns what's in the air, before the particles move.
    pub fn thrown_update(&mut self) {
        let mut weapons = std::mem::take(&mut self.thrown.weapons);
        weapons.retain_mut(|(number, weapon)| {
            let part = Particle::nth(*number as u32);
            weapon.pitch = pitch_after_a_frame(weapon.pitch, self.particle_velocity(part));
            self.object.main_particle_on[*number as usize] != 0
        });
        self.thrown.weapons = weapons;
    }

    fn particle_velocity(&self, part: Particle) -> [f32; 3] {
        [part.velocity_x(), part.velocity_y(), part.velocity_z()].map(|field| self.mem.get(field))
    }

    /// Draws the particle, if it looks like a weapon.  Everything has to be set up for other particles, and
    /// still is afterwards.
    pub fn thrown_draw(&mut self, part: Particle) -> bool {
        let Some(weapon) = self.thrown.get(part.number()) else { return false };
        let is_spinning = self.mem.get(part.flags()) & PART_SPIN_ON != 0;
        let angle = if is_spinning {
            // It goes over the top first, so it's the other way around
            PI * 0.5 - self.mem.get(part.spin()) as f32 * 2.0 * PI / 65536.0
        } else {
            weapon.pitch
        };
        let directions = flight_directions(weapon.heading, angle);

        let stack = self.mem.enter();
        let matrix = self.mem.alloca(48); // [[f32; 3]; 4]
        for (i, direction) in directions.iter().enumerate() {
            self.mem.set_floats(matrix + i as u32 * 12, &direction.map(|value| value * weapon.scale[i]));
        }
        let [x, y, mut z] = [part.x(), part.y(), part.z()].map(|field| self.mem.get(field));
        if !is_spinning {
            let floor = self.room_heightmap_height(self.common.roombuffer, x, y) + ABOVE_FLOOR;
            z = z.max(floor + reach_down(angle, self.mem.get(part.length()), self.mem.get(part.width())));
        }
        self.mem.set_floats(matrix + 36, &[x, y, z]);

        let slot = self.mem.alloca(24); // Like the ones of characters
        for (i, value) in weapon.model.iter().enumerate() {
            self.mem.set_u32(slot + i as u32 * 4, *value);
        }
        let textures = self.mem.alloca(20); // [Ptr; 5]
        self.model_slot_resolve_textures(slot, textures);
        let model = self.model_slot_get_ptr(slot);
        if model != NULL {
            self.render.global_render_light_color_rgb = [255; 3];
            self.render.global_render_light_offset_xy = [0.75, 0.60];
            // The distance from the camera only needs x, y and z, and those are at the same place
            self.character.onscreen_joint_character_data = Character::at(part.ptr());
            self.character.onscreen_joint_active = false;
            display_cull_on();
            display_zbuffer_write_on();
            self.render_generate_model_world_data(model, 1, matrix, self.common.fourthbuffer);
            self.render_rdy(model, 1, WIN_3D_MODEL, textures, 255, self.common.fourthbuffer, false, 0);
            display_depth_scene();
            display_texture_on();
            display_cull_off();
            display_zbuffer_write_off();
            display_blend_trans();
        }
        self.mem.leave(stack);
        true
    }

    /// How long the three directions of what's in a hand are.
    fn hand_scale(&mut self, ch: Character, hand: u32) -> [f32; 3] {
        let model = self.model_slot_get_ptr(ch.base_model().ptr());
        let bone_frame = self.character.temp_character_bone_frame[ch.number() as usize];
        if model == NULL || bone_frame == NULL {
            return [1.0; 3];
        }
        self.render_fill_temp_character_bone_number(model);
        let bone = self.character.temp_character_bone_number[hand as usize + 1];
        if bone == 255 {
            return [1.0; 3];
        }
        let before: [f32; 12] = self.mem.floats(SCRIPT_MATRIX);
        self.script_matrix_good_bone(bone, bone_frame, ch);
        let scale = [0, 1, 2].map(|i| {
            let [x, y, z]: [f32; 3] = self.mem.floats(SCRIPT_MATRIX + i * 12);
            let length = (x * x + y * y + z * z).sqrt();
            // Somebody who was just spawned has no pose yet
            if (0.01..4.0).contains(&length) {
                length
            } else {
                1.0
            }
        });
        self.mem.set_floats(SCRIPT_MATRIX, &before);
        scale
    }
}

// ---- what the scripts ask for

impl Game {
    /// Makes a particle look like the model at this address, which has to be the one in a hand of a
    /// character.  The particle must already have its velocity.
    pub fn particle_set_model(&mut self, particle: Ptr, model: Ptr) {
        let offset = model.wrapping_sub(MAIN_CHARACTER_DATA) % CHARACTER_SIZE as u32;
        let owner = Character::from_ptr(model.wrapping_sub(offset));
        let hand = [Character::left_model, Character::right_model]
            .iter()
            .position(|hand| owner.is_some_and(|ch| hand(ch).ptr() == model));
        let (Some(part), Some(owner), Some(hand)) = (Particle::from_ptr(particle), owner, hand) else {
            log!("ERROR:  A script wanted a particle to look like something that isn't in a hand");
            return;
        };
        let velocity = self.particle_velocity(part);
        let weapon = Weapon {
            model: [0, 1, 2, 3, 4, 5].map(|i| self.mem.u32(model + i * 4)),
            scale: self.hand_scale(owner, hand as u32),
            heading: velocity[Y].atan2(velocity[X]),
            pitch: flight_pitch(velocity),
        };
        self.thrown.forget(part.number());
        self.thrown.weapons.push((part.number(), weapon));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn assert_near(a: [f32; 3], b: [f32; 3]) {
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.001), "{a:?} {b:?}");
    }

    #[test]
    fn tips_point_to_where_they_fly() {
        assert_near(flight_directions(0.0, 0.0)[2], [1.0, 0.0, 0.0]);
        assert_near(flight_directions(PI * 0.5, 0.0)[2], [0.0, 1.0, 0.0]);
        assert_near(flight_directions(1.0, PI * 0.5)[2], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn weapons_are_never_mirrored() {
        for i in 0..100 {
            let [side, front, tip] = flight_directions(i as f32 * 0.7, i as f32 * 1.3);
            assert!(dot(side, front).abs() < 0.001 && dot(side, tip).abs() < 0.001 && dot(front, tip).abs() < 0.001);
            let cross = [
                side[1] * front[2] - side[2] * front[1],
                side[2] * front[0] - side[0] * front[2],
                side[0] * front[1] - side[1] * front[0],
            ];
            assert_near(cross, tip);
        }
    }

    #[test]
    fn spears_dont_jump_or_stand_on_their_tip() {
        let falling = [0.0, 0.0, -2.0];
        let mut pitch = flight_pitch([1.0, 0.0, 0.2]);
        for _ in 0..60 {
            let next = pitch_after_a_frame(pitch, falling);
            assert!((next - pitch).abs() <= PITCH_STEP + 0.0001);
            pitch = next;
        }
        assert!((pitch + MAX_PITCH).abs() < 0.001);
        for _ in 0..60 {
            pitch = pitch_after_a_frame(pitch, [0.0; 3]);
        }
        assert!(pitch.abs() < 0.001, "it lies flat");
    }

    #[test]
    fn the_lower_end_decides_how_far_down_it_goes() {
        assert!((reach_down(0.0, 3.0, 0.4) - 0.2).abs() < 0.001);
        assert!(reach_down(-0.4, 3.0, 0.4) > reach_down(0.4, 3.0, 0.4));
        assert!(reach_down(0.4, 3.0, 0.4) > reach_down(0.0, 3.0, 0.4));
    }

    #[test]
    fn numbers_of_particles_are_used_again() {
        let mut game = Box::<Game>::default();
        let (part, ch) = (Particle::nth(9), Character::nth(3));
        game.particle_set_model(part.ptr(), ch.right_model().ptr());
        assert!(game.thrown.is_weapon(9));
        game.thrown.forget(9);
        assert!(!game.thrown.is_weapon(9));
        // Only hands
        game.particle_set_model(part.ptr(), ch.base_model().ptr());
        game.particle_set_model(ch.ptr(), ch.left_model().ptr());
        assert!(!game.thrown.is_weapon(9));
        // It ends together with its particle
        game.particle_set_model(part.ptr(), ch.left_model().ptr());
        game.thrown_update();
        assert!(!game.thrown.is_weapon(9));
    }
}
