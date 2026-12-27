// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A Wizard's book is worn at the belt and rises beside the caster, without altering gameplay bones.
use crate::prelude::*;

const LIFT_TICKS: u8 = 8;
const BOOK_SCALE: f32 = 0.68;

fn book_item(id: u16) -> bool {
    (365..=369).contains(&id)
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 0.001 {
        v.map(|x| x / length)
    } else {
        v
    }
}

fn pose(lift: u8, tick: u32) -> ([f32; 3], [[f32; 3]; 3], u16) {
    let t = f32::from(lift.min(LIFT_TICKS)) / f32::from(LIFT_TICKS);
    let t = t * t * (3.0 - 2.0 * t);
    let yaw = -0.75 * (1.0 - t);
    let pitch = 1.0 * t;
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    // In the torso's own frame: side, front, up. Cover turns outward at the hip;
    // when opened, pages tilt up toward the caster. Position follows the torso.
    let axes = [[cy, sy, 0.0], [-sy * cp, cy * cp, sp], [sy * sp, -cy * sp, cp]];
    let bob = (tick % 48) as f32 * std::f32::consts::TAU / 48.0;
    let offset = [0.72 + 0.90 * t, 0.10 + 0.75 * t, -0.60 + 1.15 * t + bob.sin() * 0.045 * t];
    (offset, axes, u16::from(lift >= 6))
}

impl Game {
    /// One update per simulation tick, not per split-screen viewport or shadow pass.
    pub fn grimoire_pose_update(&mut self, ch: Character) {
        let i = ch.number() as usize;
        if self.mem[ch.class()] != 1 || self.mem[ch.hits()] == 0 || !book_item(self.mem.item(ch.weapon(0))) {
            self.character.grimoire_lift[i] = 0;
            return;
        }
        let rising = (self.mem[ch.action()] == ACTION_MAGIC as u8 || self.arcane_target_active(ch))
            && self.mem.get(ch.petrify_timer()) == 0;
        let lift = self.character.grimoire_lift[i];
        self.character.grimoire_lift[i] =
            if rising { lift.saturating_add(1).min(LIFT_TICKS) } else { lift.saturating_sub(1) };
    }

    /// Called only for held-model rendering (including both volume shadow passes).
    /// The regular hand/weapon matrices used by the attack engine remain unchanged.
    pub fn grimoire_render_pose(&mut self, ch: Character, slot: u16, frame: u16) -> u16 {
        if slot != 0 || self.mem[ch.class()] != 1 || !book_item(self.mem.item(ch.weapon(0))) {
            return frame;
        }
        let i = ch.number() as usize;
        let bone_frame = self.character.temp_character_bone_frame[i];
        if bone_frame == NULL {
            return frame;
        }
        self.script_matrix_good_bone(0, bone_frame, ch);
        let axes = std::array::from_fn::<_, 3, _>(|axis| {
            unit(std::array::from_fn(|k| self.mem.f32(SCRIPT_MATRIX + (axis as u32 * 3 + k as u32) * 4)))
        });
        let origin: [f32; 3] = std::array::from_fn(|k| self.mem.f32(SCRIPT_MATRIX + 36 + k as u32 * 4));
        let (offset, local_axes, frame) = pose(self.character.grimoire_lift[i], self.engine.main_game_frame);
        let to_world = |local: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|k| local[0] * axes[0][k] + local[1] * axes[1][k] + local[2] * axes[2][k])
        };
        let offset = to_world(offset);
        for (axis, local_axis) in local_axes.into_iter().enumerate() {
            let world = to_world(local_axis);
            for (k, component) in world.into_iter().enumerate() {
                self.mem.set_f32(SCRIPT_MATRIX + (axis as u32 * 3 + k as u32) * 4, component * BOOK_SCALE);
            }
        }
        for k in 0..3 {
            self.mem.set_f32(SCRIPT_MATRIX + 36 + k as u32 * 4, origin[k] + offset[k]);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn wizards(count: usize) -> (TestRoom, Vec<Character>) {
        let mut room = TestRoom::new();
        let mut heroes = Vec::new();
        for i in 0..count {
            room.object.global_spawn_class = 1;
            let h = room.spawn("CPLAYER", [(i as f32 - (count - 1) as f32 * 0.5) * 16.0, -8.0], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD + i as u8;
            room.input.player_device_controls_active[i] = 1;
            room.mem[h.intelligence()] = 50;
            room.mem[h.mana_max()] = 50;
            room.mem[h.mana()] = 50;
            room.mem.set(h.spin(), 16384);
            room.equip(h, 0, 369);
            room.equip(h, 1, 364);
            let n = h.number() as i32;
            assert!(room.arcane_set(n, 2, 232));
            assert!(room.arcane_set(n, 2, 240));
            assert!(room.arcane_set(n, 15, 232));
            assert!(room.arcane_set(n, 17, 240));
            heroes.push(h);
        }
        room.display.map_side_xy = [1.0, 0.0];
        (room, heroes)
    }

    fn frames(room: &mut TestRoom, count: u32) {
        for _ in 0..count {
            room.character_local_player_control();
            room.run(1);
        }
    }

    fn tap(room: &mut TestRoom, count: usize, button: usize) {
        for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
            buttons[button] = true;
        }
        frames(room, 1);
        for buttons in room.input.player_device_button_unpressed.iter_mut().take(count) {
            buttons[button] = true;
        }
        frames(room, 1);
    }

    #[test]
    fn book_pose_native_casts_and_aims_in_both_modes() {
        for count in [1, 2, 4] {
            let (mut room, heroes) = wizards(count);
            frames(&mut room, 4);
            for &h in &heroes {
                assert_eq!(room.character.grimoire_lift[h.number() as usize], 0);
            }
            tap(&mut room, count, 0); // Normal mode: click equipped grimoire for Magic Missile.
            frames(&mut room, 7);
            for &h in &heroes {
                assert_eq!(room.mem[h.mana()], 49);
                assert!(room.character.grimoire_lift[h.number() as usize] > 0);
            }
            frames(&mut room, 75);
            for (i, &h) in heroes.iter().enumerate() {
                assert_eq!(room.character.grimoire_lift[h.number() as usize], 0);
                let n = h.number() as i32;
                assert!(room.arcane_set(n, 15, 240));
                room.mem[h.mana()] = 50;
                room.mem[h.action()] = ACTION_STAND;
                room.input.player_device_xy[i] = [0.0, 0.0];
            }
            tap(&mut room, count, 0); // Normal mode directly through the book, then target.
            frames(&mut room, 8);
            for (i, &h) in heroes.iter().enumerate() {
                assert!(room.arcane_target_active(h));
                assert_eq!(room.mem[h.mana()], 50);
                assert_eq!(room.character.grimoire_lift[h.number() as usize], LIFT_TICKS);
                room.input.player_device_xy[i] = [0., 1.];
            }
            frames(&mut room, 7);
            for xy in room.input.player_device_xy.iter_mut().take(count) {
                *xy = [0., 0.];
            }
            tap(&mut room, count, 0);
            for &h in &heroes {
                assert!(!room.arcane_target_active(h));
                assert_eq!(room.mem[h.mana()], 49);
            }
            frames(&mut room, 75);
            // Hold the staff, using the native gesture path, to turn on mage mode.
            for (i, &h) in heroes.iter().enumerate() {
                room.press(h, 1);
                room.engine.main_game_frame += super::super::arcane::STAFF_GESTURE_TICKS;
                room.arcane_controls(i, h);
                room.release(h, 1);
                assert_eq!(room.arcane_get(h.number() as i32, 5), 1);
                assert_eq!(room.character.grimoire_lift[h.number() as usize], 0);
                assert!(room.arcane_set(h.number() as i32, 15, 232));
                room.mem[h.mana()] = 50;
            }
            tap(&mut room, count, 0);
            frames(&mut room, 7);
            for &h in &heroes {
                assert_eq!(room.mem[h.mana()], 49);
                assert!(room.character.grimoire_lift[h.number() as usize] > 0);
            }
            frames(&mut room, 75);
            tap(&mut room, count, 2);
            frames(&mut room, 8);
            for (i, &h) in heroes.iter().enumerate() {
                assert!(room.arcane_target_active(h));
                assert_eq!(room.character.grimoire_lift[h.number() as usize], LIFT_TICKS);
                room.input.player_device_xy[i] = [0., 1.];
            }
            frames(&mut room, 7);
            for xy in room.input.player_device_xy.iter_mut().take(count) {
                *xy = [0., 0.];
            }
            tap(&mut room, count, 2);
            for &h in &heroes {
                assert!(!room.arcane_target_active(h));
            }
            frames(&mut room, 75);
            for &h in &heroes {
                assert_eq!(room.character.grimoire_lift[h.number() as usize], 0);
            }
        }
    }

    #[test]
    #[ignore = "native model comparison, no visible window"]
    fn grimoire_pose_native_capture() {
        use crate::graphics::{camera::Camera, gl};
        let (mut room, heroes) = wizards(1);
        let h = heroes[0];
        room.engine.play_game_active = true;
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("grimoire-native");
        std::fs::create_dir_all(&output).unwrap();
        let input = output.join("inputs.txt");
        let output_frames = output.join("frames.txt");
        std::fs::write(&input, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(input.to_str().unwrap(), output_frames.to_str().unwrap()).unwrap();
        assert!(room.display_setup((1120, 840), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        room.display.line_mode = 3;
        room.display.volumetric_shadows_on = false;
        let capture = |room: &mut TestRoom, label: &str, turn: u16, original: bool| {
            let id = room.mem.item(h.weapon(0));
            if original {
                room.mem.set_item(h.weapon(0), 0);
            }
            room.character_bone_frame_all();
            gl::skip(false);
            let p = room.place(h);
            let cam = Camera {
                turn: [turn, 4300],
                turn_add: [0; 2],
                distance: 10.5,
                wanted_distance: 10.5,
                target: [p[0], p[1], 2.3],
            };
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&cam);
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            gl::show::<()>(|_, _| Ok(())).unwrap();
            crate::playtest::drawing::save_picture(output.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
            gl::skip(true);
            if original {
                room.mem.set_item(h.weapon(0), id);
            }
        };
        frames(&mut room, 4);
        for id in 365..=369 {
            room.equip(h, 0, id);
            frames(&mut room, 1);
            for (tag, turn) in [("front", 0), ("side", 16384), ("quarter", 8000)] {
                capture(&mut room, &format!("{id}-old-idle-{tag}"), turn, true);
                capture(&mut room, &format!("{id}-new-idle-{tag}"), turn, false);
            }
            assert!(room.arcane_set(h.number() as i32, 15, 232));
            room.mem[h.mana()] = 50;
            tap(&mut room, 1, 0);
            for tick in 0..25 {
                frames(&mut room, 1);
                capture(&mut room, &format!("{id}-cast-{tick:02}"), 8000, false);
                if tick == 8 {
                    capture(&mut room, &format!("{id}-old-cast"), 8000, true);
                    if id == 369 {
                        capture(&mut room, "369-cast-front", 0, false);
                        capture(&mut room, "369-cast-side", 16384, false);
                    }
                }
            }
            frames(&mut room, 50);
        }
        room.equip(h, 0, 369);
        let pos = room.place(h);
        room.mem.set(h.goto(), [pos[0] + 12.0, pos[1]]);
        let mut walk = 0;
        for t in 0..20 {
            room.run(1);
            if room.mem[h.action()] == ACTION_WALK {
                walk += 1;
            }
            if t % 2 == 0 {
                capture(&mut room, &format!("369-walk-{t:02}"), 8000, false);
            }
        }
        assert!(walk > 10);
        let pos = room.place(h);
        room.mem.set(h.goto(), pos);
        room.mem[h.action()] = ACTION_STAND;
        room.mem[h.default_action()] = ACTION_STAND;
        frames(&mut room, 3);
        assert!(room.arcane_set(h.number() as i32, 15, 240));
        tap(&mut room, 1, 0);
        for t in 0..20 {
            frames(&mut room, 1);
            capture(&mut room, &format!("369-aim-{t:02}"), 8000, false);
        }
        assert!(room.arcane_target_active(h));
        assert_eq!(room.character.grimoire_lift[h.number() as usize], LIFT_TICKS);
        capture(&mut room, "369-aim-front", 0, false);
        capture(&mut room, "369-aim-side", 16384, false);
        room.display.volumetric_shadows_on = true;
        capture(&mut room, "369-aim-shadow", 8000, false);
    }
}
