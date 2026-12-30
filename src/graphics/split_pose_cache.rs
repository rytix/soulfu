// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Reuse only camera-independent hostile-character skinning inside one split frame.

use crate::prelude::*;
use std::collections::{HashMap, HashSet};

const VERTEX_BYTES: usize = 64;
const CACHE_LIMIT: usize = 16 * 1024 * 1024;
type Key = (Ptr, Ptr, Ptr);

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PoseStats {
    pub hits: usize,
    pub calculated: usize,
    pub bypassed: usize,
    pub peak_bytes: usize,
}

#[derive(Default)]
pub(super) struct SplitPoseCache {
    active: bool,
    // Only native logical skeletons of ordinary hostile actors point here.
    eligible: HashMap<Ptr, (u16, u16)>,
    entries: HashMap<Key, Pose>,
    camera_dependent: HashSet<Ptr>,
    bytes: usize,
    #[cfg(test)]
    stats: PoseStats,
    #[cfg(test)]
    last: PoseStats,
    #[cfg(test)]
    force_disabled: bool,
}

struct Pose {
    header: [u8; 8],
    frame: Vec<u8>,
    bones: Vec<u8>,
    vertices: Vec<u8>,
}

fn has_anchor(vertices: &[u8]) -> bool {
    vertices.chunks_exact(VERTEX_BYTES).any(|v| v[14] & 128 != 0)
}

impl Pose {
    fn size(&self) -> usize {
        self.header.len() + self.frame.len() + self.bones.len() + self.vertices.len()
    }

    // Immutable binding ids, weight and coefficients must all match. Do
    // not overwrite even those bytes that happened to be equal.
    fn restore(&self, current: &mut [u8]) -> bool {
        if self.vertices.len() != current.len() || current.len() % VERTEX_BYTES != 0 {
            return false;
        }
        if self.vertices == current {
            return true;
        }
        if !self.vertices.chunks_exact(VERTEX_BYTES).zip(current.chunks_exact(VERTEX_BYTES))
            .all(|(a, b)| a[12..15] == b[12..15] && a[27..] == b[27..])
        {
            return false;
        }
        for (src, dst) in self.vertices.chunks_exact(VERTEX_BYTES).zip(current.chunks_exact_mut(VERTEX_BYTES)) {
            dst[..12].copy_from_slice(&src[..12]);
            dst[15..27].copy_from_slice(&src[15..27]);
        }
        true
    }
}

impl SplitPoseCache {
    fn clear(&mut self) {
        self.active = false;
        self.eligible.clear();
        self.entries.clear();
        self.camera_dependent.clear();
        self.bytes = 0;
    }

    fn begin(&mut self, enabled: bool) {
        self.clear();
        self.active = enabled;
        #[cfg(test)]
        {
            self.active &= !self.force_disabled;
            self.stats = PoseStats::default();
        }
    }

    fn finish(&mut self) {
        #[cfg(test)]
        {
            self.last = self.stats;
        }
        self.clear();
    }

    #[cfg(test)]
    pub(super) fn last_stats(&self) -> PoseStats {
        self.last
    }
}

impl Game {
    pub(super) fn begin_split_pose_cache(&mut self) {
        // Do not affect the shared screen, software golden replays or
        // editing tools. Explicit opt-out permits exact performance A/B.
        let enabled = !DEVTOOL
            && self.split.is_on()
            && self.platform.uses_gpu_renderer()
            && std::env::var_os("SOULFU_SPLIT_POSE_CACHE").as_deref() != Some(std::ffi::OsStr::new("0"));
        self.render.split_pose.begin(enabled);
        if !self.render.split_pose.active {
            return;
        }

        // The donor pose made by a Druid transition and equipment/particle
        // scratch skeletons are never here. Likewise avoid mounts, riders,
        // owned helpers, player forms and hidden/dead creatures.
        for i in 0..MAX_CHARACTER as usize {
            if self.object.main_character_on[i] == 0 {
                continue;
            }
            let ch = Character::nth(i as u32);
            let logical = self.character.temp_character_bone_frame[i];
            if logical == NULL
                || self.mem[ch.team()] != TEAM_MONSTER
                || self.mem[ch.alpha()] == 0
                || self.mem[ch.hits()] == 0
                || self.mem.get(ch.owner()) < MAX_CHARACTER
                || self.mem.get(ch.mount()) < MAX_CHARACTER
                || self.mem.get(ch.rider()) < MAX_CHARACTER
                || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8, 8) == b"CPLAYER\0"
            {
                continue;
            }
            let file = self.model_slot_get_ptr(ch.base_model().ptr());
            if file == NULL {
                continue;
            }
            let native = self.rdy_frame(file, self.mem.get(ch.frame()), 0);
            self.render.split_pose.eligible.insert(logical, (native.num_bone, native.num_joint));
        }
    }

    pub(super) fn finish_split_pose_cache(&mut self) {
        self.render.split_pose.finish();
    }

    /// Same native skinning as before. The volume and skin paths use this
    /// only in a split draw; no draw order, shadow geometry or paint changes.
    pub(super) fn split_pose_bone_frame(&mut self, base: Ptr, bone: Ptr, frame: Ptr) {
        if !self.render.split_pose.active {
            self.render_bone_frame(base, bone, frame);
            return;
        }

        let num_vertex = self.mem.u16(base);
        let num_joint = self.mem.u16(base + 4);
        let num_bone = self.mem.u16(base + 6);
        if self.render.split_pose.eligible.get(&frame) != Some(&(num_bone, num_joint))
            || num_vertex < 32
            || num_vertex > super::render::MAX_VERTEX
            || num_joint == 0
            || num_joint > super::render::MAX_JOINT
            || num_bone == 0
            || num_bone > 256
            || self.render.split_pose.camera_dependent.contains(&base)
        {
            #[cfg(test)]
            {
                self.render.split_pose.stats.bypassed += 1;
            }
            self.render_bone_frame(base, bone, frame);
            return;
        }

        let key = (base, bone, frame);
        let vertices_at = base + 8;
        let vertex_len = u32::from(num_vertex) * VERTEX_BYTES as u32;
        let frame_len = u32::from(num_bone) * 24 + u32::from(num_joint) * 12;
        let bone_len = u32::from(num_bone) * 9;
        if let Some(saved) = self.render.split_pose.entries.get(&key) {
            if saved.header.as_slice() == self.mem.slice(base, 8)
                && saved.frame == self.mem.slice(frame, frame_len)
                && saved.bones == self.mem.slice(bone, bone_len)
                && saved.restore(self.mem.slice_mut(vertices_at, vertex_len))
            {
                #[cfg(test)]
                {
                    self.render.split_pose.stats.hits += 1;
                }
                return;
            }
        }
        if let Some(old) = self.render.split_pose.entries.remove(&key) {
            self.render.split_pose.bytes -= old.size();
        }

        // Anchor coordinates explicitly read CAMERA_FORE_XYZ even with
        // identical bone inputs. Reject the entire model, not just a vertex.
        let vertices = self.mem.slice(vertices_at, vertex_len);
        if has_anchor(vertices) {
            self.render.split_pose.camera_dependent.insert(base);
            #[cfg(test)]
            {
                self.render.split_pose.stats.bypassed += 1;
            }
            self.render_bone_frame(base, bone, frame);
            return;
        }
        // Only cache a model whose indexed inputs lie in the native
        // logical rig. Any unusual data still follows the legacy path.
        let valid_bindings = vertices.chunks_exact(VERTEX_BYTES)
            .all(|v| u16::from(v[12]) < num_bone && u16::from(v[13]) < num_bone);
        let valid_joints = (0..u32::from(num_bone)).all(|i| {
            self.mem.u16(bone + i * 9 + 1) < num_joint && self.mem.u16(bone + i * 9 + 3) < num_joint
        });
        self.render_bone_frame(base, bone, frame);
        #[cfg(test)]
        {
            self.render.split_pose.stats.calculated += 1;
        }
        let needed = (8 + vertex_len + frame_len + bone_len) as usize;
        if !valid_bindings || !valid_joints || self.render.split_pose.bytes + needed > CACHE_LIMIT {
            return;
        }
        let pose = Pose {
            header: self.mem.slice(base, 8).try_into().unwrap(),
            frame: self.mem.slice(frame, frame_len).to_vec(),
            bones: self.mem.slice(bone, bone_len).to_vec(),
            vertices: self.mem.slice(vertices_at, vertex_len).to_vec(),
        };
        self.render.split_pose.bytes += pose.size();
        #[cfg(test)]
        {
            self.render.split_pose.stats.peak_bytes =
                self.render.split_pose.stats.peak_bytes.max(self.render.split_pose.bytes);
        }
        self.render.split_pose.entries.insert(key, pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_pose_restores_only_outputs_and_rejects_mutated_inputs() {
        let original: Vec<u8> = (0..128).collect();
        let pose = Pose { header: [0; 8], frame: vec![], bones: vec![], vertices: original.clone() };
        let mut changed = original.clone();
        changed[0] ^= 1;
        changed[25] ^= 1;
        changed[64 + 10] ^= 1;
        assert!(pose.restore(&mut changed));
        assert_eq!(changed, original);
        for index in [12, 13, 14, 27, 63, 64 + 12, 64 + 63] {
            let mut changed = original.clone();
            changed[0] ^= 1;
            changed[index] ^= 1;
            let before = changed.clone();
            assert!(!pose.restore(&mut changed));
            assert_eq!(changed, before, "no partial mutation on failure");
        }
        assert!(!has_anchor(&original));
        let mut anchored = original;
        anchored[64 + 14] |= 128;
        assert!(has_anchor(&anchored));
        let mut disabled = SplitPoseCache::default();
        disabled.begin(false);
        disabled.finish();
        assert_eq!(disabled.last_stats().hits, 0);
    }

    #[cfg(not(feature = "devtool"))]
    fn native_party() -> (crate::world::test_room::TestRoom, Character, Character) {
        let mut room = crate::world::test_room::TestRoom::new();
        room.spawn_player([-4.0, 0.0], 0);
        let other = room.spawn("CPLAYER", [4.0, 0.0], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, other.number());
        room.input.player_device_type[1] = PLAYER_DEVICE_KEYBOARD + 1;
        let a = room.spawn("CWUFF", [-3.0, 5.0], TEAM_MONSTER, 0);
        let b = room.spawn("CWUFF", [5.0, 7.0], TEAM_MONSTER, 0);
        room.character_bone_frame_all();
        (room.display.screen_x, room.display.screen_y) = (1024, 768);
        [room.display.virtual_x, room.display.virtual_y] = [400.0, 300.0];
        room.engine.play_game_active = true;
        room.split.is_wanted = true;
        room.platform.set_test_gpu_renderer(true);
        room.split_update();
        assert!(room.split.is_on());
        (room, a, b)
    }

    #[cfg(not(feature = "devtool"))]
    #[test]
    fn split_pose_native_rig_exact_across_views_and_actors() {
        let (mut room, a, b) = native_party();
        let file = room.model_slot_get_ptr(a.model(2).ptr());
        assert_eq!(file, room.model_slot_get_ptr(b.model(2).ptr()));
        let model = room.rdy_frame(file, 0, 0);
        let len = u32::from(model.num_vertex) * VERTEX_BYTES as u32;
        assert!(model.num_vertex >= 32);
        assert!(!has_anchor(room.mem.slice(model.vertex_data, len)));
        let frame_a = room.character.temp_character_bone_frame[a.number() as usize];
        let frame_b = room.character.temp_character_bone_frame[b.number() as usize];
        assert_ne!(frame_a, frame_b);
        let base = model.base_model_data;
        let bone = model.bone_data;
        room.render_bone_frame(base, bone, frame_a);
        let expected_a = room.mem.slice(model.vertex_data, len).to_vec();
        room.render_bone_frame(base, bone, frame_b);
        let expected_b = room.mem.slice(model.vertex_data, len).to_vec();
        assert_ne!(expected_a, expected_b);
        room.begin_split_pose_cache();
        assert!(room.render.split_pose.eligible.contains_key(&frame_a));
        assert!(room.render.split_pose.eligible.contains_key(&frame_b));

        room.split_pose_bone_frame(base, bone, frame_a);
        assert_eq!(room.mem.slice(model.vertex_data, len), expected_a);
        room.split_pose_bone_frame(base, bone, frame_b);
        assert_eq!(room.mem.slice(model.vertex_data, len), expected_b);
        room.mem.set_floats(CAMERA_FORE_XYZ, &[0.0, 1.0, 0.0]);
        room.split_pose_bone_frame(base, bone, frame_a);
        assert_eq!(room.mem.slice(model.vertex_data, len), expected_a);
        room.mem.set_floats(CAMERA_FORE_XYZ, &[1.0, 0.0, 0.0]);
        room.split_pose_bone_frame(base, bone, frame_b);
        assert_eq!(room.mem.slice(model.vertex_data, len), expected_b);
        assert_eq!(room.render.split_pose.stats.hits, 2);

        // A changed native input must calculate a fresh pose. A copied pose
        // in temporary storage is not an eligible native hostile skeleton.
        let input_len = u32::from(model.num_bone) * 24 + u32::from(model.num_joint) * 12;
        let old_input = room.mem.f32(frame_a);
        room.mem.set_f32(frame_a, old_input + 0.5);
        room.render_bone_frame(base, bone, frame_a);
        let changed = room.mem.slice(model.vertex_data, len).to_vec();
        room.split_pose_bone_frame(base, bone, frame_a);
        assert_eq!(room.mem.slice(model.vertex_data, len), changed);
        assert_eq!(room.render.split_pose.stats.hits, 2);
        room.mem.set_f32(frame_a, old_input);
        let copy = room.mem.slice(frame_a, input_len).to_vec();
        let stack = room.mem.enter();
        let donor = room.mem.alloca(input_len);
        room.mem.slice_mut(donor, input_len).copy_from_slice(&copy);
        room.split_pose_bone_frame(base, bone, donor);
        assert_eq!(room.mem.slice(model.vertex_data, len), expected_a);
        assert_eq!(room.render.split_pose.stats.bypassed, 1);
        room.mem.leave(stack);
        room.finish_split_pose_cache();
        assert_eq!(room.render.split_pose.last_stats().hits, 2);
        assert!(room.render.split_pose.entries.is_empty());
        assert!(room.render.split_pose.eligible.is_empty());
        assert!(!room.render.split_pose.active);
        room.begin_split_pose_cache();
        assert!(room.render.split_pose.entries.is_empty());
        assert_eq!(room.render.split_pose.stats.hits, 0);
        room.finish_split_pose_cache();
    }

    #[cfg(not(feature = "devtool"))]
    #[test]
    #[ignore = "actual independent 2/4-view software pixel parity, no window"]
    fn split_pose_native_split_pixels_and_commands_are_identical() {
        use crate::graphics::gl;
        use std::path::{Path, PathBuf};
        let home = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/wgpu-split-home")
            .canonicalize()
            .expect("create isolated target/wgpu-split-home first");
        for var in ["HOME", "USERPROFILE"] {
            let actual = PathBuf::from(std::env::var_os(var).expect("set isolated QA home"))
                .canonicalize()
                .unwrap();
            assert_eq!(actual, home);
        }
        let output = Path::new("target/split-pose-parity");
        std::fs::create_dir_all(output).unwrap();
        let inputs = output.join("inputs.txt");
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), output.join("frames.txt").to_str().unwrap()).unwrap();
        assert!(crate::playtest::active(), "must not open a game window");
        let (mut room, _, _) = native_party();
        assert!(room.display_setup((640, 480), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        room.map_clear();
        let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
        assert!(room.map_add_room(arena, 0., 0., 0, 5, 0, 2, 0, 1, 1, u16::MAX, 0));
        room.map_set(0, MAP_ROOM_CURRENT, 0);
        room.platform.set_test_gpu_renderer(true); // Never opens an adapter; only enables the tested path.
        room.display.line_mode = 3;
        room.display.volumetric_shadows_on = true;
        let render = |r: &mut crate::world::test_room::TestRoom, disabled: bool| {
            r.render.split_pose.force_disabled = disabled;
            r.character_bone_frame_all();
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.draw_views();
            let commands = gl::frame(|frame| frame.len()).unwrap();
            let mut pixels = Vec::new();
            gl::show::<()>(|_, row| { pixels.extend_from_slice(row); Ok(()) }).unwrap();
            (commands, pixels, r.render.split_pose.last_stats())
        };
        for count in [2usize, 4] {
            if count == 4 {
                for p in 2..4 {
                    let ch = room.spawn("CPLAYER", [p as f32 * 3.0, -3.0], TEAM_GOOD, 0);
                    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, ch.number());
                    room.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
                }
            }
            room.split_update();
            assert_eq!(room.split_players().len(), count);
            for p in 0..count {
                room.change_camera(Some(p), |camera| {
                    camera.turn = [(p as u16).wrapping_mul(16384), 8000];
                    camera.target = [0.0, 4.0, 2.0];
                    camera.distance = 35.0;
                    camera.wanted_distance = 35.0;
                });
            }
            let _ = render(&mut room, true);
            let (reference_commands, reference, disabled) = render(&mut room, true);
            let (cached_commands, cached, enabled) = render(&mut room, false);
            assert_eq!(reference_commands, cached_commands);
            assert_eq!(reference.len(), 640 * 480);
            assert!(reference.windows(2).any(|w| w[0] != w[1]), "not an empty picture");
            assert_eq!(reference, cached, "{count} independent cameras: native pixels differ");
            assert_eq!(disabled.hits, 0);
            assert!(enabled.hits > 0, "must exercise actual repeated native skinning");
            assert!(enabled.peak_bytes <= CACHE_LIMIT);
            println!("{count} views, {reference_commands} commands, {enabled:?}");
        }
    }
}
