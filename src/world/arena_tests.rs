// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the two dragons at the end of the Abyss (`BOSS000.SRF`, `PTWINS.SRC` and `MAPGEN.SRC`).

use super::test_room::TestRoom;
use crate::prelude::*;

const TWINS: [i32; 2] = [7, 8];

fn room_data(number: u32) -> Ptr {
    MAP_ROOM_DATA + number * 40
}

fn neighbors(room: &TestRoom, number: u32) -> Vec<u16> {
    let next = (0..5).map(|door| room.mem.u16(room_data(number) + 14 + door * 2));
    next.filter(|other| *other < room.map.num_map_room).collect()
}

/// A new map, and a player who just came into the arena at its end.
struct Arena {
    room: TestRoom,
    player: Character,
    number: u16,
    /// The only room next to it
    outside: u16,
    /// Where the player came in, far from the switch
    entrance: [f32; 2],
}

fn new_arena() -> Arena {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let number = room.map.num_map_room - 1;
    let outside = neighbors(&room, number as u32)[0];
    room.call("MAPGEN.SETCURRENTROOM", &[outside as i32]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut arena = Arena { room, player, number, outside, entrance: [0.0; 2] };
    arena.enter(number);
    arena
}

impl Arena {
    fn enter(&mut self, number: u16) {
        self.room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
        // Some steps from the gate
        self.room.run(1);
        let [x, y] = self.room.place(self.player);
        self.entrance = [x * 0.8, y * 0.8];
        self.wait(80);
    }

    fn stay_away(&mut self) {
        self.stand(self.entrance);
        self.room.mem[self.player.hits()] = 200;
    }

    /// The player would walk through the gate as soon as it opens.
    fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.stay_away();
            self.room.run(1);
        }
    }

    fn stand(&mut self, [x, y]: [f32; 2]) {
        self.room.mem.set(self.player.x(), x);
        self.room.mem.set(self.player.y(), y);
    }

    fn step_on_the_switch(&mut self) {
        let trap = self.room.particles("PTRAP")[0];
        self.stand([self.room.mem.get(trap.x()), self.room.mem.get(trap.y())]);
        self.room.run(60);
        self.stay_away();
    }

    fn characters(&self, script: &str) -> Vec<Character> {
        let file = self.room.file(script, SDF_FILE_IS_RUN);
        let scripts = &self.room.object.main_character_script_start;
        let all = (0..MAX_CHARACTER as u32).map(Character::nth);
        all.filter(|ch| self.room.is_alive(*ch) && scripts[ch.number() as usize] == file).collect()
    }

    fn dragons(&self) -> Vec<Character> {
        self.characters("CDRAGON")
    }

    fn gate_is_open(&self) -> bool {
        let doors = self.characters("CDOOR");
        assert_eq!(doors.len(), 1, "the arena has one way in");
        self.room.mem[doors[0].default_action()] == ACTION_KNOCK_OUT
    }

    /// Which of the two dragons the map takes for defeated.
    fn defeated(&mut self) -> [i32; 2] {
        let number = self.number as i32;
        TWINS.map(|object| self.room.map_get(number | object << 16, MAP_ROOM_DEFEATED_CHARACTER).unwrap())
    }

    fn defeat(&mut self, dragon: Character) {
        self.room.damage_character(dragon.number(), 0, 32000, 0, TEAM_GOOD);
        self.wait(60);
    }

    fn said(&self, text: &str) -> bool {
        (0..16).any(|line| self.room.mem.str(self.room.message_line(line)).contains(text))
    }
}

#[test]
fn the_dragons_wait_until_somebody_finds_the_switch() {
    let mut arena = new_arena();
    assert!(arena.dragons().is_empty());
    assert!(arena.room.encounter_boss_health().is_empty());
    assert!(!arena.gate_is_open());
    assert_eq!(arena.defeated(), [0, 0]);
    assert!(arena.said("Cross the bridge"));

    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
    assert_eq!(arena.defeated(), [0, 0]);
    let bars = arena.room.encounter_boss_health();
    assert_eq!(bars.len(), 2, "actual PTRAP enrolls two independent dragons");
    assert_eq!((bars[0].0, bars[1].0), (3, 4));
    let damaged = arena.dragons()[0];
    arena.room.mem[damaged.hits()] /= 2;
    arena.room.encounter_sync();
    let after = arena.room.encounter_boss_health();
    assert!(after.iter().any(|(_, h)| h.hp < h.max));
    assert!(after.iter().any(|(_, h)| h.hp == h.max));
}

#[test]
fn the_gate_opens_when_both_are_defeated() {
    let mut arena = new_arena();
    arena.step_on_the_switch();
    let dragons = arena.dragons();
    arena.defeat(dragons[0]);
    assert_eq!(arena.defeated().iter().sum::<i32>(), 1);
    assert_eq!(arena.room.encounter_boss_health().len(), 1);
    assert!(arena.said("One dragon is left"));
    arena.wait(120);
    assert!(!arena.gate_is_open());

    arena.defeat(dragons[1]);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.room.encounter_boss_health().is_empty());
    assert!(arena.said("The Abyss is clear"));
    arena.wait(120);
    assert!(arena.gate_is_open());
}

#[test]
fn defeated_dragons_do_not_come_back() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.step_on_the_switch();
    arena.defeat(arena.dragons()[0]);
    let before = arena.defeated();
    arena.enter(outside);
    assert!(arena.room.encounter_boss_health().is_empty());
    assert_eq!(arena.defeated(), before, "the map remembers");
    arena.enter(inside);
    assert_eq!(arena.defeated(), before);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 1);

    arena.defeat(arena.dragons()[0]);
    arena.enter(outside);
    arena.room.message_reset();
    arena.enter(inside);
    arena.wait(120);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.dragons().is_empty() && arena.gate_is_open());
    assert!(!arena.said("Cross the bridge"));
}

#[test]
fn leaving_before_the_switch_keeps_both() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.enter(outside);
    assert_eq!(arena.defeated(), [0, 0]);
    arena.enter(inside);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
}

#[test]
fn every_map_ends_with_the_arena() {
    let mut room = TestRoom::new();
    let arena = room.file("BOSS000", SDF_FILE_IS_SRF);
    let stairs = room.file("ABYSS000", SDF_FILE_IS_SRF);
    for seed in 0..6 {
        // It's where MAPGEN gets its seed from
        room.engine.main_video_frame = 1000 + seed * 77;
        room.call("MAPGEN.SETUP", &[]);
        let last = room.map.num_map_room as u32 - 1;
        let is = |room: &TestRoom, number: u32, file: Ptr| room.model_slot_get_ptr(room_data(number)) == file;
        let arenas: Vec<u32> = (0..=last).filter(|number| is(&room, *number, arena)).collect();
        assert_eq!(arenas, [last]);
        assert_ne!(room.mem[room_data(last) + 13] & MAP_ROOM_FLAG_BOSS, 0);
        let next = neighbors(&room, last);
        assert_eq!(next.len(), 1);
        assert_eq!(room.mem[room_data(next[0] as u32) + 12], room.mem[room_data(last) + 12], "same level");
        assert!(!is(&room, next[0] as u32, stairs));
    }
}
#[test]
#[ignore = "native screenshot evidence for real Abyss encounter"]
fn encounter_hud_native_twin_capture() {
    let mut arena = new_arena();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/encounter-native");
    std::fs::create_dir_all(&output).unwrap();
    let input = output.join("controls.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&input, "seed 17\n999 end\n").unwrap();
    playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    arena.room.engine.play_game_active = true;
    assert!(arena.room.display_setup((1280, 720), false));
    arena.room.display_load_all_textures();
    arena.room.display.line_mode = 3;
    arena.room.display.volumetric_shadows_on = true;
    let srf = arena.room.file("BOSS000", SDF_FILE_IS_SRF);
    arena.room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    playtest::stop_recording_for_benchmark();
    let trap = arena.room.particles("PTRAP")[0];
    let [cx, cy] = [arena.room.mem.get(trap.x()), arena.room.mem.get(trap.y())];
    arena.step_on_the_switch();
    let floor = arena.room.room_heightmap_height(arena.room.common.roombuffer, cx, cy);
    for _ in 0..120 {
        arena.room.mem.set_floats(arena.player.ptr(), &[cx, cy, floor, cx, cy]);
        arena.room.mem.set(arena.player.floor_z(), floor);
        arena.room.mem.set(arena.player.invincible_timer(), 600);
        arena.room.run(1);
    }
    let status = arena.room.file("WSTATUS", SDF_FILE_IS_RUN);
    let width = arena.room.display.virtual_x;
    let ypos = 300.0 - 3.0 * arena.room.script.script_window_scale;
    arena.room.obj_spawn(WINDOW, width * 0.5, ypos, 0.0, status, 65535);
    let dragons = arena.dragons();
    assert_eq!(dragons.len(), 2);
    let [x1, y1] = arena.room.place(dragons[0]);
    let [x2, y2] = arena.room.place(dragons[1]);
    let [x, y] = [(cx + x1 + x2) / 3.0, (cy + y1 + y2) / 3.0];
    let z = floor - 3.0;
    arena.room.mem[dragons[0].hits()] /= 2;
    arena.room.encounter_sync();
    println!("dragon positions {x1},{y1} / {x2},{y2}, altitude {z}");
    let picture = |arena: &mut Arena, name: &str, turn: u16| {
        use crate::graphics::camera::Camera;
        let max = arena.room.mem[arena.player.hits_max()];
        arena.room.mem[arena.player.hits()] = max;
        for _ in 0..2 {
            arena.room.character_bone_frame_all();
            gl::skip(false);
            arena.room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[35, 35, 45]);
            display_zbuffer_write_on();
            arena.room.display_clear_buffers();
            arena.room.display_look_from(&Camera {
                turn: [turn, 13500],
                turn_add: [0; 2],
                distance: 78.0,
                wanted_distance: 78.0,
                target: [x, y, z + 1.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            arena.room.draw_world();
            arena.room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            arena.room.encounter_draw();
            arena.room.windows_update();
        }
        playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
    };
    for (i, turn) in [0u16, 16384, 32768, 49152].into_iter().enumerate() {
        picture(&mut arena, &format!("twins-active-{i}.bmp"), turn);
    }
    arena.defeat(dragons[0]);
    picture(&mut arena, "twins-one-defeated.bmp", 16384);
}
