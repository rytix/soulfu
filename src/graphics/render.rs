// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;
use crate::script::compiler::Source;

pub const MAX_JOINT: u16 = 256;
pub const MAX_VERTEX: u16 = 16384;
pub const MAX_TEX_VERTEX: u16 = 16384;
pub const MAX_BASE_TO_CRUNCH: u16 = 256;
pub const DIVIDE_BY_255: f32 = 0.003921568627450980392156862745098;
pub const SHADOW_Z_CORRECTION: f32 = 0.100;
pub const SHADOW_MESH_SIZE: u16 = 5;

/// The detailed Kenzorn models opt into thinner cartoon outlines with an exact DDD header marker.
fn cartoon_outline_scale(flags: u16) -> f32 {
    if flags == 0xB5A5 {
        0.44
    } else {
        1.0
    }
}

pub struct RenderState {
    pub(crate) avatar_palettes: super::character_palette::AvatarPaletteCache,
    pub(super) split_pose: super::split_pose_cache::SplitPoseCache,
    // Explicit opt-in until the native A/B parity and FPS tests pass.
    pub(super) bulk_native_primitives: bool,
    #[cfg(test)]
    pub(super) bulk_primitive_calls: usize,
    pub global_render_light_color_rgb: [u8; 3],
    pub global_render_light_offset_xy: [f32; 2],
    pub global_bump_char: u16,
    pub global_bump_abort: bool,
    pub global_billboard_active: u8,
    /// TRUE if [`Game::render_bone_frame`] found something that always turns to the camera.  Who wants to
    /// know has to set it to FALSE before.
    pub turned_to_camera: bool,
    pub shadow_texture: [u32; 256],
    pub do_anchor_swap: bool,
    pub triangle_lines: u8,
    pub select_num: u16,
    pub select_list: [u16; 8192],
    pub select_index: u16,
    pub select_flag: [u16; 8192],
    pub old_front_xyz: [[f32; 3]; 256],
    pub old_side_xyz: [[f32; 3]; 256],
    pub selection_box_on: bool,
    pub selection_close_type: u8,
    pub selection_box_tl: [f32; 2],
    pub selection_box_br: [f32; 2],
    pub selection_box_min: [f32; 2],
    pub selection_box_max: [f32; 2],
    pub select_move_on: bool,
    pub select_pick_on: bool,
    pub selection_view: u8,
    pub rotation_view: u8,
    pub selection_move: u8,
    pub script_window_w: f32,
    pub script_window_h: f32,
    pub global_gnomify_working_direction_xyz: [f32; 3],
    pub global_rdy_show_joint_numbers: bool,
    pub global_rdy_detail_level: u8,
    /// Yicky thing for helping models in scripts
    pub global_num_bone: u16,
    /// Yicky thing for helping models in scripts
    pub global_bone_data: Ptr,
    pub eye_quad_xy: [[f32; 2]; 4],
    pub eye_frame_quad: [u8; 32],
    pub shadow_mesh_tex_xy: [[[f32; 2]; 5]; 5],
    pub last_triangle_added_data: Ptr,
    pub num_copy_vertex: i32,
    pub num_copy_tex_vertex: i32,
    pub num_copy_triangle: [i32; 4],
    pub render_marked_frame: u16,
    pub original_vertex_angle: [u16; 8192],
    pub global_autoshadow_vertex: u8,
}

/// Where the parts of an RDY model are, for one of its frames.
#[derive(Clone, Copy)]
pub struct RdyFrame {
    pub file: Ptr,
    pub frame: u16,
    pub frame_data: Ptr,
    pub base_model_data: Ptr,
    pub vertex_data: Ptr,
    pub num_vertex: u16,
    pub tex_vertex_data: Ptr,
    pub num_tex_vertex: u16,
    pub texture_data: Ptr,
    pub joint_data: Ptr,
    pub num_joint: u16,
    pub bone_data: Ptr,
    pub num_bone: u16,
}

impl Default for RenderState {
    fn default() -> Self {
        Self {
            avatar_palettes: Default::default(),
            split_pose: Default::default(),
            bulk_native_primitives: std::env::var_os("SOULFU_BULK_NATIVE_PRIMITIVES").as_deref() == Some(std::ffi::OsStr::new("1")),
            #[cfg(test)]
            bulk_primitive_calls: 0,
            global_render_light_color_rgb: [0; 3],
            global_render_light_offset_xy: [0.0; 2],
            global_bump_char: 0,
            global_bump_abort: false,
            global_billboard_active: 1,
            turned_to_camera: false,
            shadow_texture: [0; 256],
            do_anchor_swap: false,
            triangle_lines: 0,
            select_num: 0,
            select_list: [0; 8192],
            select_index: 0,
            select_flag: [0; 8192],
            old_front_xyz: [[0.0; 3]; 256],
            old_side_xyz: [[0.0; 3]; 256],
            selection_box_on: false,
            selection_close_type: 0,
            selection_box_tl: [0.0; 2],
            selection_box_br: [0.0; 2],
            selection_box_min: [0.0; 2],
            selection_box_max: [0.0; 2],
            select_move_on: false,
            select_pick_on: false,
            selection_view: 0,
            rotation_view: 0,
            selection_move: 0,
            script_window_w: 0.0,
            script_window_h: 0.0,
            global_gnomify_working_direction_xyz: [0.0; 3],
            global_rdy_show_joint_numbers: true,
            global_rdy_detail_level: 0,
            global_num_bone: 0,
            global_bone_data: NULL,
            eye_quad_xy: [[0.0, 0.0], [0.0, 0.5], [0.5, 0.0], [0.5, 0.5]],
            eye_frame_quad: [
                0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 2, 2, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            shadow_mesh_tex_xy: [[[0.0; 2]; 5]; 5],
            last_triangle_added_data: NULL,
            num_copy_vertex: 0,
            num_copy_tex_vertex: 0,
            num_copy_triangle: [0; 4],
            render_marked_frame: 0,
            original_vertex_angle: [0; 8192],
            global_autoshadow_vertex: 255,
        }
    }
}

impl Game {
    /// This function generates new bone frame data for a given model (skipping first 11 values).
    /// This info is translated and rotated to a world coordinate system, which can be fed into
    /// render_bone_frame() to calculate vertex positions.  Write tells us where to put the new
    /// stuff.  Matrix is a 12 value array like this...
    /// [RightX][RightY][RightZ]  (entries 0 to 2)
    /// [FrontX][FrontY][FrontZ]  (entries 3 to 5)
    /// [ Up X ][ Up Y ][ Up Z ]  (entries 6 to 8)
    /// [OffstX][OffstY][OffstZ]  (entries 9 to 11)
    /// Function returns next place to write data...
    pub fn render_generate_model_world_data(
        &mut self,
        mut data: Ptr,
        mut frame: u16,
        matrix: Ptr,
        mut write: Ptr,
    ) -> Ptr {
        let data_start = data;

        data += 3;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        if frame >= num_bone_frame {
            frame = 0;
        }
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        frame_data += 11;
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let mut num_bone = self.mem.u16(base_model_data);
        let mut joint_position_data = frame_data;

        // Calculate new bone normals...  Just rotate, no translation...
        num_bone <<= 1;
        for _i in 0..num_bone {
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 12)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 24),
            );
            write += 4;
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix + 4)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 16)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 28),
            );
            write += 4;
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix + 8)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 20)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 32),
            );
            write += 4;
            joint_position_data += 12;
        }
        // Calculate new joint positions...  Translation and rotation...
        for _i in 0..num_joint {
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 12)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 24)
                    + self.mem.f32(matrix + 36),
            );
            write += 4;
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix + 4)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 16)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 28)
                    + self.mem.f32(matrix + 40),
            );
            write += 4;
            self.mem.set_f32(
                write,
                self.mem.f32(joint_position_data) * self.mem.f32(matrix + 8)
                    + self.mem.f32(joint_position_data + 4) * self.mem.f32(matrix + 20)
                    + self.mem.f32(joint_position_data + 8) * self.mem.f32(matrix + 32)
                    + self.mem.f32(matrix + 44),
            );
            write += 4;
            joint_position_data += 12;
        }
        // Calculate shadow information...
        frame_data = joint_position_data;
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            base_model = self.mem[frame_data]; // really shadow alpha, not base_model
            self.mem[write] = base_model;
            write += 1;
            frame_data += 1;
            if base_model != 0 {
                // Rotate and translate each shadow coordinate...
                for _j in 0..4u16 {
                    self.mem.set_f32(
                        write,
                        self.mem.f32(frame_data) * self.mem.f32(matrix)
                            + self.mem.f32(frame_data + 4) * self.mem.f32(matrix + 12)
                            + self.mem.f32(matrix + 36),
                    );
                    write += 4;
                    self.mem.set_f32(
                        write,
                        self.mem.f32(frame_data) * self.mem.f32(matrix + 4)
                            + self.mem.f32(frame_data + 4) * self.mem.f32(matrix + 16)
                            + self.mem.f32(matrix + 40),
                    );
                    write += 4;
                    frame_data += 8;
                }
            }
        }
        // We should now be able to feed render_bone_frame() our old write value...
        write
    }

    /// This function generates the length of a given bone.  Bone length...
    pub fn render_crunch_bone(&mut self, mut data: Ptr, frame: u16, bone: u16, detail_level: u8) {
        let stack = self.mem.enter();
        let end_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 2;
        let num_detail_level = self.mem[data];
        data += 1;
        if detail_level >= num_detail_level {
            self.mem.leave(stack);
            return;
        }
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            self.mem.leave(stack);
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let bone_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 6;
        let num_bone = self.mem.u16(base_model_data);
        if bone >= num_bone {
            self.mem.leave(stack);
            return;
        }

        // Figure out bone/joint coordinates
        let bone_name = self.mem[bone_data + bone as u32 * 9];
        let mut start_xyz: [f32; 3] = [0.0; 3];

        let mut joint: [u16; 2] = [0; 2];
        let length: f32 = if bone_name == 0 {
            joint[0] = self.mem.u16(bone_data + 1 + bone as u32 * 9);
            joint[1] = self.mem.u16(bone_data + 3 + bone as u32 * 9);

            start_xyz[X] = self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[0] as u32 * 12);
            start_xyz[Y] = self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[0] as u32 * 12);
            start_xyz[Z] = self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[0] as u32 * 12);

            self.mem.set_f32(end_xyz, self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[1] as u32 * 12));
            self.mem
                .set_f32(end_xyz + 4, self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[1] as u32 * 12));
            self.mem
                .set_f32(end_xyz + 8, self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[1] as u32 * 12));

            // Vector from bone start to bone end to find length...
            self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) - start_xyz[X]);
            self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) - start_xyz[Y]);
            self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) - start_xyz[Z]);
            self.vector_length(end_xyz)
        } else {
            1.0
        };

        // Write length to RDY data
        self.mem.set_f32(bone_data + 5 + bone as u32 * 9, length);
        self.mem.leave(stack);
    }

    /// This function generates the bone-offset coordinates for a given vertex.
    pub fn render_crunch_vertex(
        &mut self,
        mut data: Ptr,
        frame: u16,
        vertex: u16,
        recalc_weight: bool,
        detail_level: u8,
    ) {
        let data_start = data;

        data += 2;
        let num_detail_level = self.mem[data];
        data += 1;
        if detail_level >= num_detail_level {
            return;
        }
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let bone_data = self.rdy_read_ptr(data, data_start);

        let num_vertex = self.mem.u16(base_model_data);
        base_model_data += 6;
        if vertex >= num_vertex {
            return;
        }
        let num_bone = self.mem.u16(base_model_data);
        base_model_data += 2;

        // Skip ahead to the current vertex's data
        let vertex_data = base_model_data + ((vertex as u32) << 6);
        let mut point_xyz: [f32; 3] = [0.0; 3];
        point_xyz[X] = self.mem.f32(vertex_data);
        point_xyz[Y] = self.mem.f32(vertex_data + 4);
        point_xyz[Z] = self.mem.f32(vertex_data + 8);
        let mut bone_binding: [u8; 2] = [0; 2];
        bone_binding[0] = self.mem[vertex_data + 12];
        bone_binding[1] = self.mem[vertex_data + 13];
        let mut start_xyz: [f32; 3] = [0.0; 3];
        let mut end_xyz: [f32; 3] = [0.0; 3];
        let mut height_xyz: [f32; 3] = [0.0; 3];
        let mut front_xyz: [f32; 3] = [0.0; 3];
        let mut side_xyz: [f32; 3] = [0.0; 3];
        let mut height: f32 = 0.0;
        let mut front: f32 = 0.0;
        let mut side: f32 = 0.0;
        let mut joint: [u16; 2] = [0; 2];
        let mut weight: [f32; 2] = [0.0; 2];

        // Crunch for each bone
        for i in 0..2u16 {
            // Figure out bone/joint coordinates
            joint[0] = self.mem.u16(bone_data + 1 + bone_binding[i as usize] as u32 * 9);
            joint[1] = self.mem.u16(bone_data + 3 + bone_binding[i as usize] as u32 * 9);
            start_xyz[X] = self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[0] as u32 * 12);
            start_xyz[Y] = self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[0] as u32 * 12);
            start_xyz[Z] = self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[0] as u32 * 12);

            end_xyz[X] = self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[1] as u32 * 12);
            end_xyz[Y] = self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[1] as u32 * 12);
            end_xyz[Z] = self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[1] as u32 * 12);

            front_xyz[X] = self.mem.f32(frame_data + 11 + bone_binding[i as usize] as u32 * 24);
            front_xyz[Y] = self.mem.f32(frame_data + 11 + 4 + bone_binding[i as usize] as u32 * 24);
            front_xyz[Z] = self.mem.f32(frame_data + 11 + 8 + bone_binding[i as usize] as u32 * 24);

            side_xyz[X] = self.mem.f32(frame_data + 11 + 12 + bone_binding[i as usize] as u32 * 24);
            side_xyz[Y] = self.mem.f32(frame_data + 11 + 16 + bone_binding[i as usize] as u32 * 24);
            side_xyz[Z] = self.mem.f32(frame_data + 11 + 20 + bone_binding[i as usize] as u32 * 24);

            // Vector from bone start to bone end
            end_xyz[X] -= start_xyz[X];
            end_xyz[Y] -= start_xyz[Y];
            end_xyz[Z] -= start_xyz[Z];

            // Vector from bone start to point
            height_xyz[X] = point_xyz[X] - start_xyz[X];
            height_xyz[Y] = point_xyz[Y] - start_xyz[Y];
            height_xyz[Z] = point_xyz[Z] - start_xyz[Z];

            // Calculate height value
            let length = end_xyz[X] * end_xyz[X] + end_xyz[Y] * end_xyz[Y] + end_xyz[Z] * end_xyz[Z];
            height = end_xyz[X] * height_xyz[X] + end_xyz[Y] * height_xyz[Y] + end_xyz[Z] * height_xyz[Z];
            if length > 0.0 {
                height /= length;
            } else {
                height = 0.0;
            }
            // Calculate the weight for this bone
            if recalc_weight {
                if height < 1.5 && height > -0.5 {
                    weight[i as usize] = 0.5 - height;
                    weight[i as usize] = weight[i as usize].abs();
                    weight[i as usize] = 1.0 - weight[i as usize];
                } else {
                    weight[i as usize] = 0.0;
                }
            }

            // Calculate the height position
            height_xyz[X] = start_xyz[X] + end_xyz[X] * height;
            height_xyz[Y] = start_xyz[Y] + end_xyz[Y] * height;
            height_xyz[Z] = start_xyz[Z] + end_xyz[Z] * height;
            // Calculate vector from height position (along bone) to point
            height_xyz[X] = point_xyz[X] - height_xyz[X];
            height_xyz[Y] = point_xyz[Y] - height_xyz[Y];
            height_xyz[Z] = point_xyz[Z] - height_xyz[Z];
            // Calculate front and side values
            front = front_xyz[X] * height_xyz[X] + front_xyz[Y] * height_xyz[Y] + front_xyz[Z] * height_xyz[Z];
            side = side_xyz[X] * height_xyz[X] + side_xyz[Y] * height_xyz[Y] + side_xyz[Z] * height_xyz[Z];
            // Write the values for the current vertex/bone
            self.mem.set_f32(vertex_data + 27 + ((i as u32) << 2), height);
            self.mem.set_f32(vertex_data + 35 + ((i as u32) << 2), front);
            self.mem.set_f32(vertex_data + 43 + ((i as u32) << 2), side);
        }
        if recalc_weight {
            if weight[0] > 0.98 || weight[1] < 0.02 {
                // Single bone
                self.mem[vertex_data + 14] = self.mem[vertex_data + 14] & 128 | 127;
                // Force full weight, but save anchor bit...  !!!ANCHOR!!!
            } else if weight[1] > 0.98 || weight[0] < 0.02 {
                // Single bone...  Copy second into first...
                self.mem[vertex_data + 14] = self.mem[vertex_data + 14] & 128 | 127; // Force full weight, but save anchor bit...  !!!ANCHOR!!!
                self.mem[vertex_data + 12] = self.mem[vertex_data + 13];
                self.mem.set_f32(vertex_data + 27, height);
                self.mem.set_f32(vertex_data + 35, front);
                self.mem.set_f32(vertex_data + 43, side);
            } else {
                weight[0] = 127.0 * 0.5 * (weight[0] + (1.0 - weight[1]));
                self.mem[vertex_data + 14] = self.mem[vertex_data + 14] & 128 | weight[0] as i32 as u8 & 127;
                // Save anchor bit...  !!!ANCHOR!!!
            }
        }
    }

    /// This function crunches all of the vertices and bones in an RDY file, which needs to be done
    /// before the bone animation system can be put into effect.
    pub fn render_crunch_rdy(&mut self, mut data: Ptr) {
        let data_start = data;
        let mut base_crunched: [bool; 256] = [false; 256];

        // Keep track of which we've crunched
        for i in 0..MAX_BASE_TO_CRUNCH {
            base_crunched[i as usize] = false;
        }

        let start_data = data;
        data += 2;
        let num_detail_level = self.mem[data];
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        for frame in 0..num_bone_frame {
            // Go to the current base model
            let frame_data = self
                .mem
                .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
            let base_model = self.mem[frame_data + 2];
            if !base_crunched[base_model as usize] {
                // The bone structure is held in the first frame in which a base model is used
                base_crunched[base_model as usize] = true;
                for detail_level in 0..num_detail_level {
                    let mut base_model_data =
                        data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
                    base_model_data = self.rdy_read_ptr(base_model_data, data_start);
                    let num_vertex = self.mem.u16(base_model_data);
                    base_model_data += 6;
                    let num_bone = self.mem.u16(base_model_data);

                    // Do the crunching
                    for i in 0..num_vertex {
                        if i & 63 == 0 {
                            self.startup_refresh();
                        }
                        self.render_crunch_vertex(start_data, frame, i, false, detail_level);
                    }
                    for i in 0..num_bone {
                        self.render_crunch_bone(start_data, frame, i, detail_level);
                    }
                }
            }
        }
    }

    /// This function crunches all of the vertex data for all of the RDY files...
    /// Mask lets me say if I don't really want all of the files...  Seems to do
    /// bad things if crunched multiple times (?)...
    pub fn render_crunch_all(&mut self, mask: u8) {
        let stack = self.mem.enter();
        let filename = self.mem.alloca(9); // [u8; 9]

        // Go through each file in the index
        log!("INFO:   Crunching RDY files...");
        let mut filetype: u8;
        for i in 0..self.datafile.sdf_num_files {
            self.startup_refresh();
            let index = self.datafile.sdf_index + ((i as u32) << 4);

            // Check the type of file to decompress, then hand off to a subroutine...
            if self.mem[index + 4] & mask != 0 {
                filetype = self.sdf_get_filename(i, filename);
                if filetype == SDF_FILE_IS_RDY {
                    let file_start = self.sdf_index_get_data(index);
                    self.render_crunch_rdy(file_start);
                }
            }
        }
        self.mem.leave(stack);
    }

    /// This function fills in the shadow_texture table
    pub fn setup_shadow(&mut self) {
        log!("INFO:   Setting up the shadow texture...");
        self.render.shadow_texture.fill(0);
        let index = self.sdf_find_index("SHADOW.TXT");
        if index == NULL {
            return;
        }

        // Each line has the name of a file.  It may start with one of these symbols
        let mut names = vec![];
        let mut source = Source::new(self.sdf_file(index));
        while source.next_line().is_some() {
            if let Some(mut name) = source.next_word() {
                if name[0] == b'-' || name[0] == b'=' {
                    name.extend(source.next_word().unwrap_or_default());
                }
                names.push(name);
            }
        }
        for (i, name) in names.iter().take(self.render.shadow_texture.len()).enumerate() {
            let index = self.sdf_find_index(&name[..]);
            if index != NULL {
                self.render.shadow_texture[i] = self.mem.u32(self.sdf_index_get_data(index) + 2);
            }
        }
    }

    /// This function generates vertex positions and normals, based on bone positions.
    /// Current_frame_data starts with bone information (skips first 11 values of RDY bone frame)...
    pub fn render_bone_frame(&mut self, mut base_model_data: Ptr, bone_data: Ptr, current_frame_data: Ptr) {
        let stack = self.mem.enter();
        let height_xyz = self.mem.alloca(12); // [f32; 3]
        let cross_xyz = self.mem.alloca(12); // [f32; 3]

        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!  Optimize this!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        let num_vertex = self.mem.u16(base_model_data);
        base_model_data += 6;
        let num_bone = self.mem.u16(base_model_data);
        base_model_data += 2;
        let joint_data = current_frame_data + ((num_bone as u32) << 3) + ((num_bone as u32) << 4);
        let mut height: f32;
        let mut front: f32;
        let mut side: f32;
        let mut bone_binding: [u8; 2] = [0; 2];
        for _i in 0..num_vertex {
            let vertex_xyz = base_model_data;
            base_model_data += 12;
            bone_binding[0] = self.mem[base_model_data];
            base_model_data += 1;
            bone_binding[1] = self.mem[base_model_data];
            base_model_data += 1;
            let mut bone_weight = self.mem[base_model_data];
            base_model_data += 1;
            let normal_xyz = base_model_data;
            base_model_data += 12;

            self.mem.set_f32(vertex_xyz, 0.0);
            self.mem.set_f32(vertex_xyz + 4, 0.0);
            self.mem.set_f32(vertex_xyz + 8, 0.0);
            let mut scalars = base_model_data;

            if bone_weight & 128 != 0 && (!DEVTOOL || self.render.global_billboard_active != 0) {
                // Anchor flag is set...  Do billboard style vertex coordinates...  !!!ANCHOR!!!
                self.render.turned_to_camera = true;
                bone_weight <<= 1; // Get rid of anchor flag...  !!!ANCHOR!!!

                self.mem.set_f32(normal_xyz, 1.0);
                self.mem.set_f32(normal_xyz + 4, 0.0);
                self.mem.set_f32(normal_xyz + 8, 0.0);

                for j in 0..2u8 {
                    let mut joint = self.mem.u16(
                        bone_data + ((bone_binding[j as usize] as u32) << 3) + bone_binding[j as usize] as u32 + 1,
                    );
                    let start_xyz = joint_data + ((joint as u32) << 1) * 4 + joint as u32 * 4;
                    joint = self.mem.u16(
                        bone_data + ((bone_binding[j as usize] as u32) << 3) + bone_binding[j as usize] as u32 + 3,
                    );
                    let end_xyz = joint_data + ((joint as u32) << 1) * 4 + joint as u32 * 4;
                    self.mem.set_f32(height_xyz, self.mem.f32(end_xyz) - self.mem.f32(start_xyz));
                    self.mem.set_f32(height_xyz + 4, self.mem.f32(end_xyz + 4) - self.mem.f32(start_xyz + 4));
                    self.mem.set_f32(height_xyz + 8, self.mem.f32(end_xyz + 8) - self.mem.f32(start_xyz + 8));
                    height = self.mem.f32(scalars);
                    front = self.mem.f32(scalars + 16);
                    scalars += 4;

                    // Normalize the vector...
                    self.cross_product(CAMERA_FORE_XYZ, height_xyz, cross_xyz);
                    side = self.mem.f32(
                        bone_data + ((bone_binding[j as usize] as u32) << 3) + bone_binding[j as usize] as u32 + 5,
                    );
                    side -= 0.5
                        * (self.mem.f32(CAMERA_FORE_XYZ) * self.mem.f32(height_xyz)
                            + self.mem.f32(CAMERA_FORE_XYZ + 4) * self.mem.f32(height_xyz + 4)
                            + self.mem.f32(CAMERA_FORE_XYZ + 8) * self.mem.f32(height_xyz + 8));
                    self.mem.set_f32(cross_xyz, self.mem.f32(cross_xyz) / side);
                    self.mem.set_f32(cross_xyz + 4, self.mem.f32(cross_xyz + 4) / side);
                    self.mem.set_f32(cross_xyz + 8, self.mem.f32(cross_xyz + 8) / side);

                    self.mem.set_f32(
                        vertex_xyz,
                        self.mem.f32(vertex_xyz)
                            + ((self.mem.f32(start_xyz)
                                + self.mem.f32(height_xyz) * height
                                + self.mem.f32(cross_xyz) * front)
                                * bone_weight as f32),
                    );
                    self.mem.set_f32(
                        vertex_xyz + 4,
                        self.mem.f32(vertex_xyz + 4)
                            + ((self.mem.f32(start_xyz + 4)
                                + self.mem.f32(height_xyz + 4) * height
                                + self.mem.f32(cross_xyz + 4) * front)
                                * bone_weight as f32),
                    );
                    self.mem.set_f32(
                        vertex_xyz + 8,
                        self.mem.f32(vertex_xyz + 8)
                            + ((self.mem.f32(start_xyz + 8)
                                + self.mem.f32(height_xyz + 8) * height
                                + self.mem.f32(cross_xyz + 8) * front)
                                * bone_weight as f32),
                    );
                    bone_weight = 255 - bone_weight;
                }
                // Divide by 255 to correct for bone_weight
                self.mem.set_f32(vertex_xyz, self.mem.f32(vertex_xyz) * DIVIDE_BY_255);
                self.mem.set_f32(vertex_xyz + 4, self.mem.f32(vertex_xyz + 4) * DIVIDE_BY_255);
                self.mem.set_f32(vertex_xyz + 8, self.mem.f32(vertex_xyz + 8) * DIVIDE_BY_255);
                base_model_data += 37;
            } else {
                // Anchor flag is not set...  Do normal vertex coordinates...
                bone_weight <<= 1; // Get rid of anchor flag...  !!!ANCHOR!!!
                for j in 0..2u8 {
                    let front_xyz = current_frame_data
                        + ((bone_binding[j as usize] as u32) << 4)
                        + ((bone_binding[j as usize] as u32) << 3);
                    let side_xyz = front_xyz + 12;
                    let mut joint = self.mem.u16(
                        bone_data + ((bone_binding[j as usize] as u32) << 3) + bone_binding[j as usize] as u32 + 1,
                    );
                    let start_xyz = joint_data + ((joint as u32) << 1) * 4 + joint as u32 * 4;
                    joint = self.mem.u16(
                        bone_data + ((bone_binding[j as usize] as u32) << 3) + bone_binding[j as usize] as u32 + 3,
                    );
                    let end_xyz = joint_data + ((joint as u32) << 1) * 4 + joint as u32 * 4;
                    self.mem.set_f32(height_xyz, self.mem.f32(end_xyz) - self.mem.f32(start_xyz));
                    self.mem.set_f32(height_xyz + 4, self.mem.f32(end_xyz + 4) - self.mem.f32(start_xyz + 4));
                    self.mem.set_f32(height_xyz + 8, self.mem.f32(end_xyz + 8) - self.mem.f32(start_xyz + 8));
                    if j == 0 {
                        height = self.mem.f32(scalars + 24);
                        front = self.mem.f32(scalars + 28);
                        side = self.mem.f32(scalars + 32);
                        self.mem.set_f32(
                            normal_xyz,
                            self.mem.f32(height_xyz) * height
                                + self.mem.f32(front_xyz) * front
                                + self.mem.f32(side_xyz) * side,
                        );
                        self.mem.set_f32(
                            normal_xyz + 4,
                            self.mem.f32(height_xyz + 4) * height
                                + self.mem.f32(front_xyz + 4) * front
                                + self.mem.f32(side_xyz + 4) * side,
                        );
                        self.mem.set_f32(
                            normal_xyz + 8,
                            self.mem.f32(height_xyz + 8) * height
                                + self.mem.f32(front_xyz + 8) * front
                                + self.mem.f32(side_xyz + 8) * side,
                        );
                    }

                    height = self.mem.f32(scalars);
                    front = self.mem.f32(scalars + 8);
                    side = self.mem.f32(scalars + 16);
                    scalars += 4;

                    self.mem.set_f32(
                        vertex_xyz,
                        self.mem.f32(vertex_xyz)
                            + ((self.mem.f32(start_xyz)
                                + self.mem.f32(height_xyz) * height
                                + self.mem.f32(front_xyz) * front
                                + self.mem.f32(side_xyz) * side)
                                * bone_weight as f32),
                    );
                    self.mem.set_f32(
                        vertex_xyz + 4,
                        self.mem.f32(vertex_xyz + 4)
                            + ((self.mem.f32(start_xyz + 4)
                                + self.mem.f32(height_xyz + 4) * height
                                + self.mem.f32(front_xyz + 4) * front
                                + self.mem.f32(side_xyz + 4) * side)
                                * bone_weight as f32),
                    );
                    self.mem.set_f32(
                        vertex_xyz + 8,
                        self.mem.f32(vertex_xyz + 8)
                            + ((self.mem.f32(start_xyz + 8)
                                + self.mem.f32(height_xyz + 8) * height
                                + self.mem.f32(front_xyz + 8) * front
                                + self.mem.f32(side_xyz + 8) * side)
                                * bone_weight as f32),
                    );
                    bone_weight = 255 - bone_weight;
                }
                // Divide by 255 to correct for bone_weight
                self.mem.set_f32(vertex_xyz, self.mem.f32(vertex_xyz) * DIVIDE_BY_255);
                self.mem.set_f32(vertex_xyz + 4, self.mem.f32(vertex_xyz + 4) * DIVIDE_BY_255);
                self.mem.set_f32(vertex_xyz + 8, self.mem.f32(vertex_xyz + 8) * DIVIDE_BY_255);
                base_model_data += 37;
            }
        }
        self.mem.leave(stack);
    }

    /// This function generates vertex normal info for an RDY file.  It also swaps
    /// bone attachments if the second attachment is higher weighted than the
    /// first, as normals only attach to the first bone...  Normals should
    /// attach to the bone of higher weight...  Returns TRUE if it worked,
    /// FALSE if not (because frame invalid).
    pub fn render_pregenerate_normals(&mut self, mut data: Ptr, frame: u16, detail_level: u8) -> bool {
        let stack = self.mem.enter();
        let end_xyz = self.mem.alloca(12); // [f32; 3]
        let front_xyz = self.mem.alloca(12); // [f32; 3]
        let side_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            self.mem.leave(stack);
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2] as u16;
        frame_data += 11;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let base_model_data = self.rdy_read_ptr(data, data_start);
        data += 8;
        let mut texture_data = self.rdy_read_ptr(data, data_start);
        data += 8;
        let bone_data_start = self.rdy_read_ptr(data, data_start);

        let num_vertex = self.mem.u16(base_model_data);
        let num_bone = self.mem.u16(base_model_data + 6);
        let vertex_data_start = base_model_data + 8;
        let bone_normal_data_start = frame_data;
        let joint_data_start = frame_data + num_bone as u32 * 24;

        // Clear out the normals for each vertex (swap bone bindings if need be)
        for i in 0..num_vertex {
            let normal_xyz = vertex_data_start + 15 + ((i as u32) << 6);
            self.mem.set_f32(normal_xyz, 0.0);
            self.mem.set_f32(normal_xyz + 4, 0.0);
            self.mem.set_f32(normal_xyz + 8, 0.0);
            if (self.mem[vertex_data_start + 14 + ((i as u32) << 6)] << 1) < 124 {
                // !!!ANCHOR!!!
                // Swap the bindings
                self.mem[vertex_data_start + 14 + ((i as u32) << 6)] = (127
                    - (self.mem[vertex_data_start + 14 + ((i as u32) << 6)] & 127))
                    | self.mem[vertex_data_start + 14 + ((i as u32) << 6)] & 128; // !!!ANCHOR!!!

                let k = self.mem[vertex_data_start + 12 + ((i as u32) << 6)] as u16;
                self.mem[vertex_data_start + 12 + ((i as u32) << 6)] =
                    self.mem[vertex_data_start + 13 + ((i as u32) << 6)];
                self.mem[vertex_data_start + 13 + ((i as u32) << 6)] = k as u8;
                // Swap the scalars
                self.mem.set_f32(front_xyz, self.mem.f32(vertex_data_start + 27 + ((i as u32) << 6)));
                self.mem.set_f32(front_xyz + 4, self.mem.f32(vertex_data_start + 35 + ((i as u32) << 6)));
                self.mem.set_f32(front_xyz + 8, self.mem.f32(vertex_data_start + 43 + ((i as u32) << 6)));
                self.mem.set_f32(
                    vertex_data_start + 27 + ((i as u32) << 6),
                    self.mem.f32(vertex_data_start + 31 + ((i as u32) << 6)),
                );
                self.mem.set_f32(
                    vertex_data_start + 35 + ((i as u32) << 6),
                    self.mem.f32(vertex_data_start + 39 + ((i as u32) << 6)),
                );
                self.mem.set_f32(
                    vertex_data_start + 43 + ((i as u32) << 6),
                    self.mem.f32(vertex_data_start + 47 + ((i as u32) << 6)),
                );
                self.mem.set_f32(vertex_data_start + 31 + ((i as u32) << 6), self.mem.f32(front_xyz));
                self.mem.set_f32(vertex_data_start + 39 + ((i as u32) << 6), self.mem.f32(front_xyz + 4));
                self.mem.set_f32(vertex_data_start + 47 + ((i as u32) << 6), self.mem.f32(front_xyz + 8));
            }
        }
        let mut vertex: [u16; 3] = [0; 3];
        let mut start_xyz: [f32; 3] = [0.0; 3];

        // Go through each texture triangle strip and fan, accumulating normal data as we go...
        for _i in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                texture_data += 1; // Skip flags
                let tex_alpha = self.mem[texture_data];
                texture_data += 1;

                // Strips...
                let mut num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _j in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for k in 0..num_primitive_vertex {
                        vertex[(k % 3) as usize] = self.mem.u16(texture_data);
                        texture_data += 4;

                        if k > 1 {
                            // We have a triangle...  Calculate its normal, then accumulate into each vertex...
                            start_xyz[X] = self.mem.f32(vertex_data_start + ((vertex[0] as u32) << 6));
                            start_xyz[Y] = self.mem.f32(vertex_data_start + 4 + ((vertex[0] as u32) << 6));
                            start_xyz[Z] = self.mem.f32(vertex_data_start + 8 + ((vertex[0] as u32) << 6));
                            self.mem.set_f32(end_xyz, self.mem.f32(vertex_data_start + ((vertex[1] as u32) << 6)));
                            self.mem
                                .set_f32(end_xyz + 4, self.mem.f32(vertex_data_start + 4 + ((vertex[1] as u32) << 6)));
                            self.mem
                                .set_f32(end_xyz + 8, self.mem.f32(vertex_data_start + 8 + ((vertex[1] as u32) << 6)));
                            self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) - start_xyz[X]);
                            self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) - start_xyz[Y]);
                            self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) - start_xyz[Z]);
                            self.mem.set_f32(side_xyz, self.mem.f32(vertex_data_start + ((vertex[2] as u32) << 6)));
                            self.mem
                                .set_f32(side_xyz + 4, self.mem.f32(vertex_data_start + 4 + ((vertex[2] as u32) << 6)));
                            self.mem
                                .set_f32(side_xyz + 8, self.mem.f32(vertex_data_start + 8 + ((vertex[2] as u32) << 6)));
                            self.mem.set_f32(side_xyz, self.mem.f32(side_xyz) - start_xyz[X]);
                            self.mem.set_f32(side_xyz + 4, self.mem.f32(side_xyz + 4) - start_xyz[Y]);
                            self.mem.set_f32(side_xyz + 8, self.mem.f32(side_xyz + 8) - start_xyz[Z]);
                            self.cross_product(end_xyz, side_xyz, front_xyz);
                            if k & 1 != 0 {
                                self.mem.set_f32(front_xyz, -self.mem.f32(front_xyz));
                                self.mem.set_f32(front_xyz + 4, -self.mem.f32(front_xyz + 4));
                                self.mem.set_f32(front_xyz + 8, -self.mem.f32(front_xyz + 8));
                            }
                            if tex_alpha < 255 {
                                // Make multipass textures not mess up cartoon lines...
                                self.mem.set_f32(front_xyz, self.mem.f32(front_xyz) * 0.125);
                                self.mem.set_f32(front_xyz + 4, self.mem.f32(front_xyz + 4) * 0.125);
                                self.mem.set_f32(front_xyz + 8, self.mem.f32(front_xyz + 8) * 0.125);
                            }
                            for m in 0..3u16 {
                                let normal_xyz = vertex_data_start + 15 + ((vertex[m as usize] as u32) << 6);
                                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) + self.mem.f32(front_xyz));
                                self.mem.set_f32(
                                    normal_xyz + 4,
                                    self.mem.f32(normal_xyz + 4) + self.mem.f32(front_xyz + 4),
                                );
                                self.mem.set_f32(
                                    normal_xyz + 8,
                                    self.mem.f32(normal_xyz + 8) + self.mem.f32(front_xyz + 8),
                                );
                            }
                        }
                    }
                }

                // Fans...
                num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _j in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for k in 0..num_primitive_vertex {
                        if k == 0 {
                            vertex[k as usize] = self.mem.u16(texture_data);
                        } else {
                            vertex[2 - (k & 1) as usize] = self.mem.u16(texture_data);
                        }
                        texture_data += 4;

                        if k > 1 {
                            // We have a triangle...  Calculate its normal, then accumulate into each vertex...
                            start_xyz[X] = self.mem.f32(vertex_data_start + ((vertex[0] as u32) << 6));
                            start_xyz[Y] = self.mem.f32(vertex_data_start + 4 + ((vertex[0] as u32) << 6));
                            start_xyz[Z] = self.mem.f32(vertex_data_start + 8 + ((vertex[0] as u32) << 6));
                            self.mem.set_f32(end_xyz, self.mem.f32(vertex_data_start + ((vertex[1] as u32) << 6)));
                            self.mem
                                .set_f32(end_xyz + 4, self.mem.f32(vertex_data_start + 4 + ((vertex[1] as u32) << 6)));
                            self.mem
                                .set_f32(end_xyz + 8, self.mem.f32(vertex_data_start + 8 + ((vertex[1] as u32) << 6)));
                            self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) - start_xyz[X]);
                            self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) - start_xyz[Y]);
                            self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) - start_xyz[Z]);
                            self.mem.set_f32(side_xyz, self.mem.f32(vertex_data_start + ((vertex[2] as u32) << 6)));
                            self.mem
                                .set_f32(side_xyz + 4, self.mem.f32(vertex_data_start + 4 + ((vertex[2] as u32) << 6)));
                            self.mem
                                .set_f32(side_xyz + 8, self.mem.f32(vertex_data_start + 8 + ((vertex[2] as u32) << 6)));
                            self.mem.set_f32(side_xyz, self.mem.f32(side_xyz) - start_xyz[X]);
                            self.mem.set_f32(side_xyz + 4, self.mem.f32(side_xyz + 4) - start_xyz[Y]);
                            self.mem.set_f32(side_xyz + 8, self.mem.f32(side_xyz + 8) - start_xyz[Z]);
                            self.cross_product(end_xyz, side_xyz, front_xyz);
                            if tex_alpha < 255 {
                                // Make multipass textures not mess up cartoon lines...
                                self.mem.set_f32(front_xyz, self.mem.f32(front_xyz) * 0.125);
                                self.mem.set_f32(front_xyz + 4, self.mem.f32(front_xyz + 4) * 0.125);
                                self.mem.set_f32(front_xyz + 8, self.mem.f32(front_xyz + 8) * 0.125);
                            }
                            for m in 0..3u16 {
                                let normal_xyz = vertex_data_start + 15 + ((vertex[m as usize] as u32) << 6);
                                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) + self.mem.f32(front_xyz));
                                self.mem.set_f32(
                                    normal_xyz + 4,
                                    self.mem.f32(normal_xyz + 4) + self.mem.f32(front_xyz + 4),
                                );
                                self.mem.set_f32(
                                    normal_xyz + 8,
                                    self.mem.f32(normal_xyz + 8) + self.mem.f32(front_xyz + 8),
                                );
                            }
                        }
                    }
                }
            }
        }
        let mut joint: [u16; 2] = [0; 2];
        let mut height_xyz: [f32; 3] = [0.0; 3];
        let mut point_xyz: [f32; 3] = [0.0; 3];

        // Normalize the normals for each vertex, and calculate the bone binding scalars
        for i in 0..num_vertex {
            let mut normal_xyz = vertex_data_start + 15 + ((i as u32) << 6);
            let mut length = self.vector_length(normal_xyz);
            if length > 0.01 {
                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / length);
                self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / length);
                self.mem.set_f32(normal_xyz + 8, self.mem.f32(normal_xyz + 8) / length);
            }
            let bone = self.mem[vertex_data_start + 12 + ((i as u32) << 6)] as u16;
            joint[0] = self.mem.u16(bone_data_start + 1 + bone as u32 * 9);
            joint[1] = self.mem.u16(bone_data_start + 3 + bone as u32 * 9);

            // Yucky stuff...  Similar to crunch_vertex...
            start_xyz[X] = self.mem.f32(joint_data_start + joint[0] as u32 * 3 * 4);
            start_xyz[Y] = self.mem.f32(joint_data_start + 4 + joint[0] as u32 * 3 * 4);
            start_xyz[Z] = self.mem.f32(joint_data_start + 8 + joint[0] as u32 * 3 * 4);

            self.mem.set_f32(end_xyz, self.mem.f32(joint_data_start + joint[1] as u32 * 3 * 4));
            self.mem.set_f32(end_xyz + 4, self.mem.f32(joint_data_start + 4 + joint[1] as u32 * 3 * 4));
            self.mem.set_f32(end_xyz + 8, self.mem.f32(joint_data_start + 8 + joint[1] as u32 * 3 * 4));

            self.mem.set_f32(front_xyz, self.mem.f32(bone_normal_data_start + bone as u32 * 6 * 4));
            self.mem.set_f32(front_xyz + 4, self.mem.f32(bone_normal_data_start + 4 + bone as u32 * 6 * 4));
            self.mem.set_f32(front_xyz + 8, self.mem.f32(bone_normal_data_start + 8 + bone as u32 * 6 * 4));
            self.mem.set_f32(side_xyz, self.mem.f32(bone_normal_data_start + 12 + bone as u32 * 6 * 4));
            self.mem.set_f32(side_xyz + 4, self.mem.f32(bone_normal_data_start + 16 + bone as u32 * 6 * 4));
            self.mem.set_f32(side_xyz + 8, self.mem.f32(bone_normal_data_start + 20 + bone as u32 * 6 * 4));

            // Point to find scalars for...
            point_xyz[X] = self.mem.f32(normal_xyz) + start_xyz[X];
            point_xyz[Y] = self.mem.f32(normal_xyz + 4) + start_xyz[Y];
            point_xyz[Z] = self.mem.f32(normal_xyz + 8) + start_xyz[Z];

            // Vector from bone start to bone end
            self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) - start_xyz[X]);
            self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) - start_xyz[Y]);
            self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) - start_xyz[Z]);

            // Vector from bone start to point
            height_xyz[X] = self.mem.f32(normal_xyz);
            height_xyz[Y] = self.mem.f32(normal_xyz + 4);
            height_xyz[Z] = self.mem.f32(normal_xyz + 8);

            // Calculate height value
            length = self.mem.f32(end_xyz) * self.mem.f32(end_xyz)
                + self.mem.f32(end_xyz + 4) * self.mem.f32(end_xyz + 4)
                + self.mem.f32(end_xyz + 8) * self.mem.f32(end_xyz + 8);
            let mut height = self.mem.f32(end_xyz) * height_xyz[X]
                + self.mem.f32(end_xyz + 4) * height_xyz[Y]
                + self.mem.f32(end_xyz + 8) * height_xyz[Z];
            if length > 0.0 {
                height /= length;
            } else {
                height = 0.0;
            }

            // Calculate the height position
            height_xyz[X] = start_xyz[X] + self.mem.f32(end_xyz) * height;
            height_xyz[Y] = start_xyz[Y] + self.mem.f32(end_xyz + 4) * height;
            height_xyz[Z] = start_xyz[Z] + self.mem.f32(end_xyz + 8) * height;

            // Calculate vector from height position (along bone) to point
            height_xyz[X] = point_xyz[X] - height_xyz[X];
            height_xyz[Y] = point_xyz[Y] - height_xyz[Y];
            height_xyz[Z] = point_xyz[Z] - height_xyz[Z];

            // Calculate front and side values
            let front = self.mem.f32(front_xyz) * height_xyz[X]
                + self.mem.f32(front_xyz + 4) * height_xyz[Y]
                + self.mem.f32(front_xyz + 8) * height_xyz[Z];
            let side = self.mem.f32(side_xyz) * height_xyz[X]
                + self.mem.f32(side_xyz + 4) * height_xyz[Y]
                + self.mem.f32(side_xyz + 8) * height_xyz[Z];

            // Write the normal scalars
            normal_xyz = vertex_data_start + 51 + ((i as u32) << 6);
            self.mem.set_f32(normal_xyz, height);
            self.mem.set_f32(normal_xyz + 4, front);
            self.mem.set_f32(normal_xyz + 8, side);
        }
        self.mem.leave(stack);
        true
    }

    /// Finds the parts of a model.  If it doesn't have the frame, the first one is used.
    pub fn rdy_frame(&self, file: Ptr, frame: u16, detail_level: u8) -> RdyFrame {
        let num_base_model = self.mem[file + 3] as u32;
        let frame = if frame < self.mem.u16(file + 4) { frame } else { 0 };
        let base_models = file + 6 + 256 + MAX_DDD_SHADOW_TEXTURE;
        let frames = base_models + num_base_model * 20 * DETAIL_LEVEL_MAX;
        let frame_data = self.mem.u32(frames + frame as u32 * BONE_FRAME_ENTRY_SIZE);

        // Go to the current base model
        let base_model = self.mem[frame_data + 2] as u32;
        let base_model = base_models + (base_model + num_base_model * detail_level as u32) * 20;
        let [base_model_data, tex_vertex_data, texture_data, joint_data, bone_data] =
            [0, 4, 8, 12, 16].map(|at| self.rdy_read_ptr(base_model + at, file));
        let [num_vertex, num_tex_vertex, num_joint, num_bone] =
            [0, 2, 4, 6].map(|at| self.mem.u16(base_model_data + at));
        RdyFrame {
            file,
            frame,
            frame_data,
            base_model_data,
            vertex_data: base_model_data + 8,
            num_vertex,
            tex_vertex_data,
            num_tex_vertex,
            texture_data,
            joint_data,
            num_joint,
            bone_data,
            num_bone,
        }
    }

    /// This function draws an RDY object model.  If bone_frame_data is non-NULL, it is used
    /// to generate vertex locations using render_bone_frame...  Should skip first 11 bytes
    /// of bone frame...
    /// Eye frame is for the per-texture RENDER_EYE_FLAG for tex vertex offsets...  Should be
    /// from 0-31
    pub fn render_rdy(
        &mut self,
        file: Ptr,
        frame: u16,
        mode: u8,
        textures: Ptr,
        alpha: u8,
        bone_frame_data: Ptr,
        petrify: bool,
        eye_frame: u8,
    ) {
        let (detail_level, line_size) = self.rdy_detail();
        let model = self.rdy_frame(file, frame, detail_level);

        // Figure out if any of the joints are onscreen or not...
        if self.character.onscreen_joint_active {
            if !self.render_onscreen_joints(&model, bone_frame_data) {
                self.character.onscreen_joint_active = false;
                return;
            }
        } else {
            // Window rendering mode has to remember this stuff for attached parts...
            self.render.global_bone_data = model.bone_data;
            self.render.global_num_bone = model.num_bone;
        }

        // Generate vertex coordinates based on bone locations...
        if bone_frame_data != NULL {
            self.split_pose_bone_frame(model.base_model_data, model.bone_data, bone_frame_data);
        }

        if DEVTOOL && mode & 240 != WIN_3D_MODEL {
            self.model_editor_draw(&model, mode, alpha);
            return;
        }
        self.render_rdy_skin(&model, textures, alpha, petrify, eye_frame);
        if self.display.line_mode & 1 != 0 {
            self.render_rdy_lines(&model, line_size * cartoon_outline_scale(self.mem.u16(model.file)));
        }
        if DEVTOOL && self.render.triangle_lines != 0 {
            self.model_draw_triangle_lines(&model);
        }
    }

    /// How detailed a model is and how thick its cartoon lines are.  In the world, that depends on how far
    /// the character is.
    fn rdy_detail(&self) -> (u8, f32) {
        let detail_level = self.render.global_rdy_detail_level;
        if !self.display.drawing_world {
            return (detail_level, 0.125);
        }
        let [x, y, z] = self.character_from_camera(3.00);
        let [fore_x, fore_y, fore_z] = self.mem.floats(CAMERA_FORE_XYZ);
        let distance = (x * fore_x + y * fore_y + z * fore_z).clamp(0.001, 160.0);
        ((detail_level as f32 * distance / 160.0) as i32 as u8, (distance + 60.0) * CHAR_LINE_SIZE)
    }

    /// Where the character that's being drawn is, seen from the camera.
    fn character_from_camera(&self, height: f32) -> [f32; 3] {
        let ch = self.character.onscreen_joint_character_data;
        let [x, y, z] = self.mem.floats(CAMERA_XYZ);
        [self.mem.get(ch.x()) - x, self.mem.get(ch.y()) - y, self.mem.get(ch.z()) + height - z]
    }

    /// Finds where the joints of the character are on the screen, and if the mouse is over them.  Returns false
    /// if they're all outside of it.
    // A Druid render pose can differ from the logical skeleton. Mouse and
    // selection still use native joints, never the visual donor pose.
    pub(crate) fn render_druid_logical_visibility(&mut self, file: Ptr, frame: u16, bones: Ptr) -> bool {
        let model = self.rdy_frame(file, frame, 0);
        self.render_onscreen_joints(&model, bones)
    }

    fn render_onscreen_joints(&mut self, model: &RdyFrame, bone_frame_data: Ptr) -> bool {
        let joint_xyz = bone_frame_data + model.num_bone as u32 * 24;
        if DEVTOOL && self.input.key_down[SCANCODE_F11] {
            // Draw joints...
            display_texture_off();
            for i in 0..model.num_joint as u32 {
                let [x, y, z] = self.mem.floats(joint_xyz + i * 12);
                self.display_solid_marker(DARK_RED, x, y, z, self.mem.f32(model.joint_data + i * 4));
            }
        }

        self.render_find_named_bones(model);
        self.character.temp_character_frame_event = self.mem[model.frame_data + 1];

        // Transform by the onscreen matrix...
        let matrix: [f32; 16] = self.mem.floats(ONSCREEN_MATRIX);
        let [width, height] = [self.display.virtual_x, self.display.virtual_y];
        let onscreen_joints = self.common.fourthbuffer;
        let mut num: u16 = 0;
        for i in 0..model.num_joint as u32 {
            let [x, y, z] = self.mem.floats(joint_xyz + i * 12);
            let [screen_x, screen_y, _, depth]: [f32; 4] =
                std::array::from_fn(|n| matrix[n] * x + matrix[n + 4] * y + matrix[n + 8] * z + matrix[n + 12]);
            if depth != 0.0 {
                let screen_x = screen_x / depth * (width / 2.0) + (width / 2.0);
                let screen_y = screen_y / depth * (-height / 2.0) + (height / 2.0);
                // The second size is enlarged to make the onscreen check pass easier...
                let size = self.mem.f32(model.joint_data + i * 4);
                let scale = ONSCREEN_CLICK_SCALE / depth;
                self.mem.set_floats(
                    onscreen_joints + num as u32 * 16,
                    &[screen_x, screen_y, size * scale, (size + 1.5) * scale],
                );
                num += 1;
            }
        }
        self.character.num_onscreen_joint = num;

        // All onscreen locations figured...  Do we have to draw it?
        let we_have_to_draw_it = (0..num as u32).any(|i| {
            let [x, y, _, size] = self.mem.floats(onscreen_joints + i * 16);
            x > -size && y > -size && size > 0.0 && x < width + size && y < height + size
        });
        if we_have_to_draw_it {
            self.display.onscreen_draw_count += 1;
            if self.input.mouse_last_object == NULL {
                self.render_character_under_mouse();
            }
        }
        we_have_to_draw_it
    }

    /// Finds the bone numbers for named bones...  Left, Right, Left2, Right2, Saddle...
    pub fn render_find_named_bones(&mut self, model: &RdyFrame) {
        self.character.temp_character_bone_number = [255; 8];
        for i in 0..model.num_bone {
            let name = self.mem[model.bone_data + i as u32 * 9] & 7;
            self.character.temp_character_bone_number[name as usize] = i as u8;
        }
    }

    /// Figures out if the cursor is over the character that's being drawn, with the joints that are on the
    /// screen...
    fn render_character_under_mouse(&mut self) {
        if self.network_guest_readonly() || self.input.mouse_is_elsewhere {
            return;
        }
        // Was this mouse over this character last time?
        let character = self.character.onscreen_joint_character;
        if self.input.mouse_last_item == character && character < MAX_CHARACTER {
            // Yup, highlight it...  But only if we move mouse...  'Cause it's annoying to have characters
            // flashing red all the time...
            if self.input.mouse_text_timer > 0
                || self.input.mouse_x != self.input.mouse_last_x
                || self.input.mouse_y != self.input.mouse_last_y
            {
                self.mem[LINE_COLOR] = 255;
                self.mem[LINE_COLOR + 1] = 64;

                // Call the character's script to get its name...
                self.input.mouse_text_timer = MOUSE_TEXT_TIME;
                self.fast_run_script(
                    self.object.main_character_script_start[character as usize],
                    FAST_FUNCTION_GETNAME,
                    Character::nth(character as u32).ptr(),
                );
                self.mem.strcpy(MOUSE_TEXT, NAME_STRING);
            }
        }

        // Is it over it now?
        let is_over = (0..self.character.num_onscreen_joint as u32).any(|i| {
            let [x, y, size] = self.mem.floats(self.common.fourthbuffer + i * 16);
            let [x, y] = [x - self.input.mouse_x, y - self.input.mouse_y];
            y * y + x * x < size * size
        });
        if is_over {
            let [x, y, z] = self.character_from_camera(0.0);
            let distance = x * x + y * y + z * z;
            if distance < self.input.mouse_character_distance {
                // Remember that we're over it, but don't color line yet in case there's a better one...
                self.input.mouse_character_distance = distance;
                self.input.mouse_current_item = self.character.onscreen_joint_character;
            }
        }
    }

    /// Draws the triangles of a model with each of its textures.
    fn render_rdy_skin(&mut self, model: &RdyFrame, textures: Ptr, alpha: u8, petrify: bool, mut eye_frame: u8) {
        let bulk = self.render.bulk_native_primitives && !DEVTOOL && self.platform.uses_gpu_renderer() && !crate::playtest::active();
        let original_color = self.mem.u32(textures + 16);
        let palette = self.render.avatar_palettes.texture(
            &self.mem,
            self.mem.u32(textures),
            self.mem.u32(textures + 12),
            original_color,
        );
        let color = if palette.is_some() { 0xFF_FFFF } else { original_color };
        let mut data = model.texture_data;
        for i in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[data];
            data += 1;
            if texture_mode == 0 {
                continue;
            }
            // Funky thing to make layer'd triangles not blip - since we don't do multitexturing...
            display_depth_layer(i as i32);

            let [flags, texture_alpha] = [self.mem[data], self.mem[data + 1]];
            data += 2;
            let is_enviro = flags & RENDER_ENVIRO_FLAG != 0;
            let is_cartoon = flags & RENDER_CARTOON_FLAG != 0;
            let is_light = flags & RENDER_LIGHT_FLAG != 0;
            if let Some(texture) = palette.filter(|_| !(petrify && is_enviro)) {
                display_pick_texture(texture);
            } else {
                self.render_pick_texture(self.mem.u32(textures + i as u32 * 4), is_enviro, petrify);
            }
            self.render_texture_color(flags, color, alpha, texture_alpha, petrify);
            if flags & RENDER_PAPER_FLAG != 0 {
                display_paperdoll_on();
            }
            if flags & RENDER_NOCULL_FLAG != 0 {
                display_cull_off();
            }

            // How far the texture is moved...
            let [move_x, move_y] = if is_enviro {
                if is_cartoon {
                    // Pan around texture to simulate light direction...
                    self.render.global_render_light_offset_xy
                } else {
                    [0.5, 0.5]
                }
            } else if flags & RENDER_EYE_FLAG == 0 {
                [0.0, 0.0]
            } else if !is_cartoon {
                // Normal bounced animation...  0, 1, 2, 3, 2, 1...
                eye_frame &= 31;
                self.render.eye_quad_xy[self.render.eye_frame_quad[eye_frame as usize] as usize]
            } else if flags & RENDER_NO_LINE_FLAG != 0 {
                // Quick quads animation (for gears)...
                self.render.eye_quad_xy[(eye_frame >> 1 & 3) as usize]
            } else {
                // Smoothly scrolling texture...
                [0.0, eye_frame as f32 * 0.03125]
            };
            let matrix: [f32; 6] = self.mem.floats(ROTATE_ENVIRO_MATRIX);

            // Strips, and then fans...
            for start in [display_start_strip, display_start_fan] {
                let num_primitive = self.mem.u16(data);
                data += 2;
                for _ in 0..num_primitive {
                    let num_vertex = self.mem.u16(data);
                    data += 2;
                    start();
                    if bulk {
                        #[cfg(test)]
                        { self.render.bulk_primitive_calls += 1; }
                        // Same source indices, arithmetic, texel animation, environment
                        // mapping, color and primitive ordering as the scalar path.
                        let mem=&self.mem;
                        super::gl::texture_vertices((0..u32::from(num_vertex)).map(|k| {
                            let at=data+4*k;
                            let vertex=model.vertex_data+u32::from(mem.u16(at))*64;
                            let tex_vertex=model.tex_vertex_data+u32::from(mem.u16(at+2))*8;
                            let [x,y]=if is_enviro {
                                let [x,y,z]:[f32;3]=mem.floats(vertex+15);
                                [x*matrix[0]+y*matrix[1]+z*matrix[2],x*matrix[3]+y*matrix[4]+z*matrix[5]]
                            } else {mem.floats(tex_vertex)};
                            (mem.floats(vertex),[x+move_x,y+move_y])
                        }));
                        data+=u32::from(num_vertex)*4;
                        display_end();
                        continue;
                    }
                    for _ in 0..num_vertex {
                        let vertex = model.vertex_data + self.mem.u16(data) as u32 * 64;
                        let tex_vertex = model.tex_vertex_data + self.mem.u16(data + 2) as u32 * 8;
                        data += 4;
                        let [x, y] = if is_enviro {
                            // Environment mapped...  It depends on where the vertex looks to
                            let [x, y, z]: [f32; 3] = self.mem.floats(vertex + 15);
                            [
                                x * matrix[0] + y * matrix[1] + z * matrix[2],
                                x * matrix[3] + y * matrix[4] + z * matrix[5],
                            ]
                        } else {
                            self.mem.floats(tex_vertex)
                        };
                        display_texpos_xy(x + move_x, y + move_y);
                        self.display_vertex(vertex);
                    }
                    display_end();
                }
            }

            // Turn everything back on...
            if flags & RENDER_NOCULL_FLAG != 0 {
                display_cull_on();
            }
            if flags & RENDER_PAPER_FLAG != 0 {
                display_paperdoll_off();
            }
            if !is_light && texture_alpha < 255 {
                display_zbuffer_write_on();
            }
        }
    }

    /// Tells the graphics card which texture we're gonna use...
    fn render_pick_texture(&self, texture: Ptr, is_enviro: bool, petrify: bool) {
        let number = if petrify && is_enviro {
            // DWhite.RGB...
            self.display.texture_petrify
        } else if texture == NULL {
            // Shouldn't happen...
            0
        } else {
            let number = self.mem.u32(texture + 2);
            if petrify && number == self.display.texture_armor {
                // Use the stone armor texture...
                self.display.texture_armorst
            } else {
                // Okay for petrified things like eyes that don't have any color to 'em...
                number
            }
        };
        display_pick_texture(self.localized_signage_texture(number));
    }

    /// Picks the color of a texture, and how it's blended with what's behind it.
    fn render_texture_color(&mut self, flags: u8, color: u32, alpha: u8, texture_alpha: u8, petrify: bool) {
        let mut rgb = if flags & RENDER_COLOR_FLAG == 0 {
            [255, 255, 255]
        } else if petrify {
            [163, 147, 126]
        } else {
            [(color >> 16) as u8, (color >> 8) as u8, color as u8]
        };
        let is_light = flags & RENDER_LIGHT_FLAG != 0;
        if !is_light {
            // Tint the object's color by the lighting values we setup earlier...
            for (part, light) in rgb.iter_mut().zip(self.render.global_render_light_color_rgb) {
                *part = ((*part as i32 * light as i32) >> 8) as u8;
            }
        }
        self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&rgb);
        if !is_light && alpha == 255 && texture_alpha == 255 {
            display_blend_off();
            self.display_color(COLOR_TEMP);
            return;
        }

        let mut both_alpha = ((alpha as i32 * texture_alpha as i32) >> 8) as u8;
        if is_light {
            display_blend_light();
        } else {
            if texture_alpha < 255 {
                display_zbuffer_write_off();
            }
            display_blend_trans();
            if flags & RENDER_EYE_FLAG != 0 {
                // Make eyes always bright, regardless of invisibility amount...
                both_alpha = ((255 + both_alpha as i32) >> 1) as u8;
            }
        }
        self.mem[COLOR_TEMP + 3] = both_alpha;
        self.display_color_alpha(COLOR_TEMP);
    }

    /// Draws the cartoon lines of a model: the triangles that look away, a bit bigger than it.
    fn render_rdy_lines(&mut self, model: &RdyFrame, line_size: f32) {
        let bulk = self.render.bulk_native_primitives && !DEVTOOL && self.platform.uses_gpu_renderer() && !crate::playtest::active();
        display_texture_off();
        display_cull_frontface();
        display_blend_off();
        self.display_color(LINE_COLOR);
        let mut data = model.texture_data;
        for i in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[data];
            data += 1;
            if texture_mode == 0 {
                continue;
            }
            // Funky thing to make layer'd triangles not blip - since we don't do multitexturing...
            display_depth_layer(i as i32);

            let has_lines = self.mem[data] & RENDER_NO_LINE_FLAG == 0;
            data += 2;
            // Strips, and then fans...
            for start in [display_start_strip, display_start_fan] {
                let num_primitive = self.mem.u16(data);
                data += 2;
                for _ in 0..num_primitive {
                    let num_vertex = self.mem.u16(data) as u32;
                    data += 2;
                    if has_lines {
                        start();
                        if bulk {
                            #[cfg(test)]
                            { self.render.bulk_primitive_calls += 1; }
                            let mem=&self.mem;
                            super::gl::vertex_positions((0..num_vertex).map(|k| {
                                let vertex=model.vertex_data+u32::from(mem.u16(data+k*4))*64;
                                let [x,y,z]:[f32;3]=mem.floats(vertex);
                                let [nx,ny,nz]:[f32;3]=mem.floats(vertex+15);
                                [x+nx*line_size,y+ny*line_size,z+nz*line_size]
                            }));
                        } else {
                        for k in 0..num_vertex {
                            let vertex = model.vertex_data + self.mem.u16(data + k * 4) as u32 * 64;
                            let [x, y, z]: [f32; 3] = self.mem.floats(vertex);
                            let [normal_x, normal_y, normal_z]: [f32; 3] = self.mem.floats(vertex + 15);
                            display_vertex_xyz(
                                x + normal_x * line_size,
                                y + normal_y * line_size,
                                z + normal_z * line_size,
                            );
                        }
                        }
                        display_end();
                    }
                    data += 4 * num_vertex;
                }
            }
        }
        display_texture_on();
        display_cull_on();
    }

    /// This function sets up the texture coordinates for the shadow meshes...
    pub fn render_shadow_setup(&mut self) {
        for y in 0..SHADOW_MESH_SIZE {
            for x in 0..SHADOW_MESH_SIZE {
                self.render.shadow_mesh_tex_xy[y as usize][x as usize][X] =
                    x as f32 / (SHADOW_MESH_SIZE as i32 - 1) as f32;
                self.render.shadow_mesh_tex_xy[y as usize][x as usize][Y] =
                    y as f32 / (SHADOW_MESH_SIZE as i32 - 1) as f32;
            }
        }
    }

    /// This function draws an RDY object model's shadow.  This is one used ingame...
    /// Other one is for windows...
    pub fn render_rdy_character_shadow(
        &mut self,
        mut data: Ptr,
        ch: Character,
        mut main_alpha: u8,
        scale: f32,
        z: f32,
    ) {
        let stack = self.mem.enter();
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        let x = self.mem.get(ch.x());
        let y = self.mem.get(ch.y());
        self.mem.set_f32(vertex_xyz + 8, z + SHADOW_Z_CORRECTION);
        main_alpha = ((main_alpha as i32 * self.mem[ch.alpha()] as i32) >> 8) as u8; // Modulate by character alpha...
        let mut frame = self.mem.get(ch.frame());

        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            frame = 0;
        }
        data += 256;
        let texture_data = data;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;

        // Draw the shadow
        for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            // Shadow has several layers...
            let mut alpha = self.mem[data];
            data += 1;
            if alpha != 0 {
                alpha = ((alpha as i32 * main_alpha as i32) >> 8) as u8;
                self.mem[SHADOW_COLOR + 3] = alpha;
                self.display_color_alpha(SHADOW_COLOR);
                display_pick_texture(self.render.shadow_texture[self.mem[texture_data + i as u32] as usize]);

                // Draw a simple flat shadow at the character's foot level...
                display_start_fan();
                display_texpos_xy(0.0, 0.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.get(ch.side_x()) * self.mem.f32(data)
                        + self.mem.get(ch.front_x()) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.get(ch.side_y()) * self.mem.f32(data)
                        + self.mem.get(ch.front_y()) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 0.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.get(ch.side_x()) * self.mem.f32(data)
                        + self.mem.get(ch.front_x()) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.get(ch.side_y()) * self.mem.f32(data)
                        + self.mem.get(ch.front_y()) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.get(ch.side_x()) * self.mem.f32(data)
                        + self.mem.get(ch.front_x()) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.get(ch.side_y()) * self.mem.f32(data)
                        + self.mem.get(ch.front_y()) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(0.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.get(ch.side_x()) * self.mem.f32(data)
                        + self.mem.get(ch.front_x()) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.get(ch.side_y()) * self.mem.f32(data)
                        + self.mem.get(ch.front_y()) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;
                display_end();
            }
        }
        self.mem.leave(stack);
    }

    /// This function draws an RDY object model's shadow.
    pub fn render_rdy_shadow(&mut self, mut data: Ptr, frame: u16, x: f32, y: f32, z: f32, mode: u8) {
        let stack = self.mem.enter();
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            self.mem.leave(stack);
            return;
        }
        data += 256;
        let texture_data = data;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        let mut onscreen_x: f32;
        let mut onscreen_y: f32;
        if DEVTOOL {
            if mode & 15 == 1 {
                // Select and modify points...
                if self.render.selection_close_type == BORDER_SELECT {
                    data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
                    for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                        let alpha = self.mem[data];
                        data += 1;
                        if alpha != 0 {
                            for j in 0..4u16 {
                                let item = (i << 4) + j;
                                if !self.select_inlist(item) {
                                    (onscreen_x, onscreen_y) = self.render_get_point_xy(
                                        self.mem.f32(data) + x,
                                        self.mem.f32(data + 4) + y,
                                        0.0,
                                    );
                                    if onscreen_x > self.render.selection_box_tl[X]
                                        && onscreen_x < self.render.selection_box_br[X]
                                        && onscreen_y > self.render.selection_box_tl[Y]
                                        && onscreen_y < self.render.selection_box_br[Y]
                                    {
                                        self.select_add(item, data);
                                    }
                                }
                                data += 8;
                            }
                        }
                    }
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_ALL {
                    data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
                    for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                        let alpha = self.mem[data];
                        data += 1;
                        if alpha != 0 {
                            for j in 0..4u16 {
                                let item = (i << 4) + j;
                                if !self.select_inlist(item) {
                                    self.select_add(item, data);
                                }
                                data += 8;
                            }
                        }
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_INVERT {
                    data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
                    for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                        let alpha = self.mem[data];
                        data += 1;
                        if alpha != 0 {
                            for j in 0..4u16 {
                                let item = (i << 4) + j;
                                if !self.select_inlist(item) {
                                    self.select_add(item, data);
                                } else {
                                    // Items with a NULL data get removed later
                                    self.mem.set_u32(SELECT_DATA + self.render.select_index as u32 * 4, NULL);
                                }
                                data += 8;
                            }
                        }
                    }
                    let mut i: u16 = 0;
                    while i < self.render.select_num {
                        if self.mem.u32(SELECT_DATA + i as u32 * 4) == NULL {
                            self.select_remove(i);
                            i -= 1;
                        }
                        i += 1;
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_CONNECTED {
                    data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
                    for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                        let alpha = self.mem[data];
                        data += 1;
                        if alpha != 0 {
                            let mut item = i << 4;
                            if self.select_inlist(item)
                                || self.select_inlist(item + 1)
                                || self.select_inlist(item + 2)
                                || self.select_inlist(item + 3)
                            {
                                for j in 0..4u16 {
                                    item = (i << 4) + j;
                                    if !self.select_inlist(item) {
                                        self.select_add(item, data);
                                    }
                                    data += 8;
                                }
                            } else {
                                data += 32;
                            }
                        } else {
                            data += 32;
                        }
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_MOVE {
                    if self.render.select_move_on {
                        if let Some((t1, t2, _)) = self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y) {
                            self.mem.set_f32(SELECT_OFFSET_XYZ, t1);
                            self.mem.set_f32(SELECT_OFFSET_XYZ + 4, t2);
                        }
                        self.render_tex_move(false);
                    } else {
                        if let Some((t3, t4, _)) = self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y) {
                            self.mem.set_f32(SELECT_CENTER_XYZ, t3);
                            self.mem.set_f32(SELECT_CENTER_XYZ + 4, t4);
                        }
                        self.select_update_xy();
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_CROSS_HAIRS {
                    if let Some((t5, t6, _)) = self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y) {
                        self.mem.set_f32(SELECT_CENTER_XYZ, t5);
                        self.mem.set_f32(SELECT_CENTER_XYZ + 4, t6);
                    }
                    self.render.selection_close_type = 0;
                }

                // Draw the shadow vertices
                display_texture_off();
                data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
                for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                    let alpha = self.mem[data];
                    data += 1;
                    if alpha != 0 {
                        for j in 0..4u16 {
                            let item = (i << 4) + j;
                            if self.select_inlist(item) {
                                self.display_marker(WHITE, self.mem.f32(data) + x, self.mem.f32(data + 4) + y, z, 0.05);
                            } else {
                                self.display_marker(BLUE, self.mem.f32(data) + x, self.mem.f32(data + 4) + y, z, 0.05);
                            }
                            data += 8;
                        }
                    }
                }
            }
            display_texture_on();
        }

        display_zbuffer_write_off();

        // Draw the shadow
        data = frame_data + 11 + num_bone as u32 * 24 + num_joint as u32 * 12;
        for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            let alpha = self.mem[data];
            data += 1;
            if alpha != 0 {
                self.mem[SHADOW_COLOR + 3] = alpha;
                self.display_color_alpha(SHADOW_COLOR);
                display_pick_texture(self.render.shadow_texture[self.mem[texture_data + i as u32] as usize]);
                display_start_fan();
                display_texpos_xy(0.0, 0.0);
                self.mem.set_f32(
                    vertex_xyz,
                    self.mem.f32(SCRIPT_MATRIX) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 12) * self.mem.f32(data + 4)
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    self.mem.f32(SCRIPT_MATRIX + 4) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 16) * self.mem.f32(data + 4)
                        + y,
                );
                self.mem.set_f32(vertex_xyz + 8, z);
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 0.0);
                self.mem.set_f32(
                    vertex_xyz,
                    self.mem.f32(SCRIPT_MATRIX) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 12) * self.mem.f32(data + 4)
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    self.mem.f32(SCRIPT_MATRIX + 4) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 16) * self.mem.f32(data + 4)
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    self.mem.f32(SCRIPT_MATRIX) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 12) * self.mem.f32(data + 4)
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    self.mem.f32(SCRIPT_MATRIX + 4) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 16) * self.mem.f32(data + 4)
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(0.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    self.mem.f32(SCRIPT_MATRIX) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 12) * self.mem.f32(data + 4)
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    self.mem.f32(SCRIPT_MATRIX + 4) * self.mem.f32(data)
                        + self.mem.f32(SCRIPT_MATRIX + 16) * self.mem.f32(data + 4)
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_end();
            }
        }

        display_zbuffer_write_on();
        self.mem.leave(stack);
    }

    /// This function helps us find a bone by a given name, by building us a cute little table...
    pub fn render_fill_temp_character_bone_number(&mut self, file: Ptr) {
        let model = self.rdy_frame(file, 0, 0);
        self.render_find_named_bones(&model);
    }

    /// This function returns a pointer to the start of a given frame's data.
    /// Returns NULL if external frames or if there's some other problem...
    pub fn get_start_of_frame(&self, mut data: Ptr, frame: u16) -> Ptr {
        let flags = self.mem.u16(data);
        data += 3;
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            return NULL;
        }
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return NULL;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let mut frame_data = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        frame_data = self.mem.u32(frame_data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        frame_data
    }
}

#[cfg(test)]
mod contour_tests {
    use super::cartoon_outline_scale;

    #[test]
    fn only_the_exact_opt_in_marker_changes_line_width() {
        assert_eq!(cartoon_outline_scale(0xB5A5), 0.44);
        for flags in [0, 0xBFFF, 0xB5A4, 0xFFFF] {
            assert_eq!(cartoon_outline_scale(flags), 1.0);
        }
    }
}
