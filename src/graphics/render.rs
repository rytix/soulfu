// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const MAX_SHADOW_TEXTURE: i32 = 256;
pub const MAX_JOINT: u16 = 256;
pub const MAX_VERTEX: u16 = 16384;
pub const MAX_TEX_VERTEX: u16 = 16384;
pub const MAX_BASE_TO_CRUNCH: u16 = 256;
pub const DIVIDE_BY_255: f32 = 0.003921568627450980392156862745098;
pub const SHADOW_Z_CORRECTION: f32 = 0.100;
pub const SHADOW_MESH_SIZE: u16 = 5;

pub struct RenderState {
    pub global_render_light_color_rgb: [u8; 3],
    pub global_render_light_offset_xy: [f32; 2],
    pub global_bump_char: u16,
    pub global_bump_abort: bool,
    pub global_billboard_active: u8,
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

impl Default for RenderState {
    fn default() -> Self {
        Self {
            global_render_light_color_rgb: [0; 3],
            global_render_light_offset_xy: [0.0; 2],
            global_bump_char: 0,
            global_bump_abort: false,
            global_billboard_active: 1,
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
        // Clear out the table
        log!("INFO:   Setting up the shadow texture...");
        for i in 0..MAX_SHADOW_TEXTURE {
            self.render.shadow_texture[i as usize] = 0;
        }

        // Fill in the table
        let mut i: i32 = 0;
        if self.sdf_open("SHADOW.TXT") {
            while self.sdf_read_line() && i < MAX_SHADOW_TEXTURE {
                // Check for a file...
                if self.src_read_token(TOKEN_BUFFER) {
                    if self.mem[TOKEN_BUFFER] == b'-' || self.mem[TOKEN_BUFFER] == b'=' {
                        self.src_read_token(TOKEN_BUFFER + 1);
                    }
                    let mut data = self.sdf_find_index(TOKEN_BUFFER);
                    let mut value: u32 = 0;
                    if data != NULL {
                        data = self.sdf_index_get_data(data);
                        value = self.mem.u32(data + 2);
                    }
                    self.render.shadow_texture[i as usize] = value;
                    i += 1;
                }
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

    /// This function draws an RDY object model.  If bone_frame_data is non-NULL, it is used
    /// to generate vertex locations using render_bone_frame...  Should skip first 11 bytes
    /// of bone frame...
    /// Eye frame is for the per-texture RENDER_EYE_FLAG for tex vertex offsets...  Should be
    /// from 0-31
    pub fn render_rdy(
        &mut self,
        mut data: Ptr,
        mut frame: u16,
        mode: u8,
        mut texture_file_data_block: Ptr,
        main_alpha: u8,
        bone_frame_data: Ptr,
        petrify: bool,
        mut eye_frame: u8,
    ) {
        let stack = self.mem.enter();
        let texpos_xy = self.mem.alloca(8); // [f32; 2]
        let distance_xyz = self.mem.alloca(12); // [f32; 3]
        let temporary_particle_data = self.mem.alloca(88); // [u8; 88]
        let mut start_data: Ptr = NULL;
        if DEVTOOL {
            start_data = data;
        }
        let data_start = data;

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
        data += MAX_DDD_SHADOW_TEXTURE;

        let mut distance_to_camera: f32;
        let detail_level: u8;
        let cartoon_line_size: f32;

        if self.display.drawing_world {
            self.mem.set_f32(
                distance_xyz,
                self.mem.f32(self.character.onscreen_joint_character_data) - self.mem.f32(CAMERA_XYZ),
            );
            self.mem.set_f32(
                distance_xyz + 4,
                self.mem.f32(self.character.onscreen_joint_character_data + 4) - self.mem.f32(CAMERA_XYZ + 4),
            );
            self.mem.set_f32(
                distance_xyz + 8,
                self.mem.f32(self.character.onscreen_joint_character_data + 8) + 3.00 - self.mem.f32(CAMERA_XYZ + 8),
            );
            distance_to_camera = self.mem.f32(distance_xyz) * self.mem.f32(CAMERA_FORE_XYZ)
                + self.mem.f32(distance_xyz + 4) * self.mem.f32(CAMERA_FORE_XYZ + 4)
                + self.mem.f32(distance_xyz + 8) * self.mem.f32(CAMERA_FORE_XYZ + 8);
            if distance_to_camera < 0.001 {
                distance_to_camera = 0.001;
            }
            if distance_to_camera > 160.0 {
                distance_to_camera = 160.0;
            }
            cartoon_line_size = (distance_to_camera + 60.0) * CHAR_LINE_SIZE;
            detail_level = (self.render.global_rdy_detail_level as f32 * distance_to_camera / 160.0) as i32 as u8;
        } else {
            cartoon_line_size = 0.125;
            detail_level = self.render.global_rdy_detail_level;
        }

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];

        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let tex_vertex_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let mut texture_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let joint_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let bone_data = self.rdy_read_ptr(data, data_start);

        let mut vertex_data = base_model_data;
        let num_vertex = self.mem.u16(vertex_data);
        vertex_data += 2;
        let num_tex_vertex = self.mem.u16(vertex_data);
        vertex_data += 2;
        let num_joint = self.mem.u16(vertex_data);
        vertex_data += 2;
        let num_bone = self.mem.u16(vertex_data);
        vertex_data += 2;
        let mut dot: f32;
        let mut inworld_joint_xyz: Ptr;

        // Figure out if any of the joints are onscreen or not...
        if self.character.onscreen_joint_active {
            if DEVTOOL {
                // Draw joints...
                if self.input.key_down[SCANCODE_F11] {
                    display_texture_off();
                    inworld_joint_xyz = bone_frame_data + ((num_bone as u32) << 4) + ((num_bone as u32) << 3);
                    for i in 0..num_joint {
                        self.display_solid_marker(
                            DARK_RED,
                            self.mem.f32(inworld_joint_xyz),
                            self.mem.f32(inworld_joint_xyz + 4),
                            self.mem.f32(inworld_joint_xyz + 8),
                            self.mem.f32(joint_data + ((i as u32) << 2)),
                        );
                        inworld_joint_xyz += 12;
                    }
                }
            }

            // Find the bone numbers for named bones...  Left, Right, Left2, Right2...  Also get
            // the frame event flags...
            for i in 0..8u16 {
                self.character.temp_character_bone_number[i as usize] = 255;
            }
            for i in 0..num_bone {
                self.character.temp_character_bone_number[(self.mem[bone_data + i as u32 * 9] & 7) as usize] = i as u8;
            }
            self.character.temp_character_frame_event = self.mem[frame_data + 1];

            // Go ahead and do the onscreen joint stuff...
            let mut onscreen_joint_xyss = self.common.fourthbuffer;
            inworld_joint_xyz = bone_frame_data + ((num_bone as u32) << 4) + ((num_bone as u32) << 3);
            self.character.num_onscreen_joint = 0;
            for i in 0..num_joint {
                // Transform by the onscreen matrix...
                self.mem.set_f32(
                    onscreen_joint_xyss,
                    self.mem.f32(ONSCREEN_MATRIX) * self.mem.f32(inworld_joint_xyz)
                        + self.mem.f32(ONSCREEN_MATRIX + 16) * self.mem.f32(inworld_joint_xyz + 4)
                        + self.mem.f32(ONSCREEN_MATRIX + 32) * self.mem.f32(inworld_joint_xyz + 8)
                        + self.mem.f32(ONSCREEN_MATRIX + 48),
                );
                self.mem.set_f32(
                    onscreen_joint_xyss + 4,
                    self.mem.f32(ONSCREEN_MATRIX + 4) * self.mem.f32(inworld_joint_xyz)
                        + self.mem.f32(ONSCREEN_MATRIX + 20) * self.mem.f32(inworld_joint_xyz + 4)
                        + self.mem.f32(ONSCREEN_MATRIX + 36) * self.mem.f32(inworld_joint_xyz + 8)
                        + self.mem.f32(ONSCREEN_MATRIX + 52),
                );
                dot = self.mem.f32(ONSCREEN_MATRIX + 12) * self.mem.f32(inworld_joint_xyz)
                    + self.mem.f32(ONSCREEN_MATRIX + 28) * self.mem.f32(inworld_joint_xyz + 4)
                    + self.mem.f32(ONSCREEN_MATRIX + 44) * self.mem.f32(inworld_joint_xyz + 8)
                    + self.mem.f32(ONSCREEN_MATRIX + 60);
                if dot != 0.0 {
                    self.mem.set_f32(onscreen_joint_xyss, self.mem.f32(onscreen_joint_xyss) / dot);
                    self.mem.set_f32(onscreen_joint_xyss + 4, self.mem.f32(onscreen_joint_xyss + 4) / dot);
                    self.mem.set_f32(
                        onscreen_joint_xyss,
                        self.mem.f32(onscreen_joint_xyss) * (self.display.virtual_x / 2.0),
                    );
                    self.mem.set_f32(
                        onscreen_joint_xyss,
                        self.mem.f32(onscreen_joint_xyss) + (self.display.virtual_x / 2.0),
                    );
                    self.mem.set_f32(
                        onscreen_joint_xyss + 4,
                        self.mem.f32(onscreen_joint_xyss + 4) * (-self.display.virtual_y / 2.0),
                    );
                    self.mem.set_f32(
                        onscreen_joint_xyss + 4,
                        self.mem.f32(onscreen_joint_xyss + 4) + (self.display.virtual_y / 2.0),
                    );
                    self.character.num_onscreen_joint += 1;
                    dot = ONSCREEN_CLICK_SCALE / dot;
                    self.mem.set_f32(onscreen_joint_xyss + 8, self.mem.f32(joint_data + ((i as u32) << 2)) * dot); // Joint size...
                    self.mem
                        .set_f32(onscreen_joint_xyss + 12, (self.mem.f32(joint_data + ((i as u32) << 2)) + 1.5) * dot); // Joint size...  Enlarged to make onscreen check pass easier...
                    onscreen_joint_xyss += 16;
                }
                inworld_joint_xyz += 12;
            }

            // All onscreen locations figured...  Do we have to draw it?
            let mut we_have_to_draw_it = false;
            onscreen_joint_xyss = self.common.fourthbuffer;
            let mut i: u16 = 0;
            while i < self.character.num_onscreen_joint {
                if self.mem.f32(onscreen_joint_xyss) > -self.mem.f32(onscreen_joint_xyss + 12)
                    && self.mem.f32(onscreen_joint_xyss + 4) > -self.mem.f32(onscreen_joint_xyss + 12)
                    && self.mem.f32(onscreen_joint_xyss + 12) > 0.0
                    && self.mem.f32(onscreen_joint_xyss)
                        < self.display.virtual_x + self.mem.f32(onscreen_joint_xyss + 12)
                    && self.mem.f32(onscreen_joint_xyss + 4)
                        < self.display.virtual_y + self.mem.f32(onscreen_joint_xyss + 12)
                {
                    we_have_to_draw_it = true;
                    i = self.character.num_onscreen_joint;
                }
                onscreen_joint_xyss += 16;
                i += 1;
            }
            if !we_have_to_draw_it {
                self.character.onscreen_joint_active = false;
                self.mem.leave(stack);
                return;
            }
            self.display.onscreen_draw_count += 1;
            // Figure out if the cursor is over this character...
            if self.input.mouse_last_object == NULL {
                // Was this mouse over this character last time?
                if self.input.mouse_last_item == self.character.onscreen_joint_character {
                    // Yup, highlight it...
                    if self.character.onscreen_joint_character < MAX_CHARACTER {
                        // But only if we move mouse...  'Cause it's annoying to have characters flashing red all the time...
                        if self.input.mouse_text_timer > 0
                            || self.input.mouse_x != self.input.mouse_last_x
                            || self.input.mouse_y != self.input.mouse_last_y
                        {
                            self.mem[LINE_COLOR] = 255;
                            self.mem[LINE_COLOR + 1] = 64;

                            // Handle mouse over names...
                            self.input.mouse_text_timer = MOUSE_TEXT_TIME;
                            if self.character.onscreen_joint_character < MAX_CHARACTER {
                                // Call the character's script to get its name...
                                self.fast_run_script(
                                    self.object.main_character_script_start
                                        [self.character.onscreen_joint_character as usize],
                                    FAST_FUNCTION_GETNAME,
                                    character_ptr(self.character.onscreen_joint_character as u32),
                                );
                                self.mem.strcpy(MOUSE_TEXT, NAME_STRING);
                            }
                        }
                    }
                }
                // Is it over it now?
                onscreen_joint_xyss = self.common.fourthbuffer;
                i = 0;
                while i < self.character.num_onscreen_joint {
                    self.mem.set_f32(distance_xyz, self.mem.f32(onscreen_joint_xyss) - self.input.mouse_x);
                    dot = self.mem.f32(onscreen_joint_xyss + 4) - self.input.mouse_y;
                    if (dot * dot + self.mem.f32(distance_xyz) * self.mem.f32(distance_xyz))
                        < self.mem.f32(onscreen_joint_xyss + 8) * self.mem.f32(onscreen_joint_xyss + 8)
                    {
                        // What distance are we at?
                        self.mem.set_f32(
                            distance_xyz,
                            self.mem.f32(self.character.onscreen_joint_character_data) - self.mem.f32(CAMERA_XYZ),
                        );
                        self.mem.set_f32(
                            distance_xyz + 4,
                            self.mem.f32(self.character.onscreen_joint_character_data + 4)
                                - self.mem.f32(CAMERA_XYZ + 4),
                        );
                        self.mem.set_f32(
                            distance_xyz + 8,
                            self.mem.f32(self.character.onscreen_joint_character_data + 8)
                                - self.mem.f32(CAMERA_XYZ + 8),
                        );
                        dot = self.mem.f32(distance_xyz) * self.mem.f32(distance_xyz)
                            + self.mem.f32(distance_xyz + 4) * self.mem.f32(distance_xyz + 4)
                            + self.mem.f32(distance_xyz + 8) * self.mem.f32(distance_xyz + 8);
                        if dot < self.input.mouse_character_distance {
                            // Remember that we're over it, but don't color line yet in case there's a better one...
                            self.input.mouse_character_distance = dot;
                            self.input.mouse_current_item = self.character.onscreen_joint_character;
                            i = self.character.num_onscreen_joint;
                        }
                    }
                    onscreen_joint_xyss += 16;
                    i += 1;
                }
            }
        } else {
            // Window rendering mode has to remember this stuff for attached parts...
            self.render.global_bone_data = bone_data;
            self.render.global_num_bone = num_bone;
        }

        // Generate vertex coordinates based on bone locations...
        if bone_frame_data != NULL {
            self.render_bone_frame(base_model_data, bone_data, bone_frame_data);
        }
        let mut num_primitive: u16;
        let mut j: u16;
        let mut k: u16;
        let mut start_xy: [f32; 2] = [0.0; 2];
        let mut d: f32;
        let mut y: f32;
        let mut x: f32;

        'sw1: {
            match if DEVTOOL { mode & 240 } else { WIN_3D_MODEL } {
                WIN_3D_VERTEX => {
                    // Show selected joints...
                    display_texture_off();
                    let joint_position_data = frame_data + 11 + num_bone as u32 * 24;
                    let mut best_data = joint_position_data;
                    if mode & 15 == 11 {
                        let mut primitive_data = joint_data;
                        display_zbuffer_off();
                        for _i in 0..num_joint {
                            d = self.mem.f32(primitive_data);
                            if d < 0.05 {
                                d = 0.05;
                            }
                            self.display_solid_marker(
                                DARK_RED,
                                self.mem.f32(best_data),
                                self.mem.f32(best_data + 4),
                                self.mem.f32(best_data + 8),
                                d,
                            );
                            best_data += 12;
                            primitive_data += 4;
                        }
                        display_zbuffer_on();
                        primitive_data = joint_data;
                        best_data = joint_position_data;
                        for i in 0..num_joint {
                            d = self.mem.f32(primitive_data);
                            if d < 0.05 {
                                d = 0.05;
                            }
                            if self.select_inlist(i) {
                                // Selected joint
                                self.display_marker(
                                    WHITE,
                                    self.mem.f32(best_data),
                                    self.mem.f32(best_data + 4),
                                    self.mem.f32(best_data + 8),
                                    d,
                                );
                            } else {
                                // Unselected joint
                                self.display_marker(
                                    RED,
                                    self.mem.f32(best_data),
                                    self.mem.f32(best_data + 4),
                                    self.mem.f32(best_data + 8),
                                    d,
                                );
                            }
                            best_data += 12;
                            primitive_data += 4;
                        }
                    } else {
                        for i in 0..num_joint {
                            if mode & 15 >= 6 && self.select_inlist(i) {
                                // Selected joint
                                self.display_marker(
                                    WHITE,
                                    self.mem.f32(best_data),
                                    self.mem.f32(best_data + 4),
                                    self.mem.f32(best_data + 8),
                                    0.05,
                                );
                                if self.render.global_rdy_show_joint_numbers {
                                    display_paperdoll_on();
                                    display_texture_on();
                                    self.mem.set_f32(temporary_particle_data, self.mem.f32(best_data));
                                    self.mem.set_f32(temporary_particle_data + 4, self.mem.f32(best_data + 4));
                                    self.mem.set_f32(temporary_particle_data + 8, self.mem.f32(best_data + 8));
                                    self.mem.set_f32(temporary_particle_data + 36, 0.5);
                                    self.mem.set_f32(temporary_particle_data + 40, 0.5);
                                    self.mem.set_u32(temporary_particle_data + 44, self.display.texture_ascii_ptr);
                                    self.mem[temporary_particle_data + 48] = 255;
                                    self.mem[temporary_particle_data + 49] = 255;
                                    self.mem[temporary_particle_data + 50] = 255;
                                    self.mem[temporary_particle_data + 51] = i as u8;
                                    self.mem.set_u16(temporary_particle_data + 56, 0);
                                    self.mem.set_u16(temporary_particle_data + 60, PART_SPIN_ON | PART_NUMBER_ON);
                                    self.mem[temporary_particle_data + 79] = 255;
                                    self.particle_draw(temporary_particle_data);
                                    display_texture_off();
                                    display_paperdoll_off();
                                }
                            } else {
                                // Unselected joint
                                self.display_marker(
                                    RED,
                                    self.mem.f32(best_data),
                                    self.mem.f32(best_data + 4),
                                    self.mem.f32(best_data + 8),
                                    0.05,
                                );
                            }
                            best_data += 12;
                        }
                    }

                    // Show movement offset...
                    if mode & 15 == 13 {
                        self.display_color(GREEN);
                        display_start_line();
                        display_vertex_xyz(0.0, 0.0, 0.0);
                        display_vertex_xyz(self.mem.f32(frame_data + 3), self.mem.f32(frame_data + 7), 0.0);
                        display_end();
                    }

                    // Select vertices on box close...
                    if self.render.selection_close_type == BORDER_SELECT {
                        data = vertex_data;
                        for i in 0..num_vertex {
                            if !self.select_inlist(i) && self.mem[data + 63] as i32 == 0 {
                                (x, y) = self.render_get_point_xy(
                                    self.mem.f32(data),
                                    self.mem.f32(data + 4),
                                    self.mem.f32(data + 8),
                                );
                                if x > self.render.selection_box_tl[X]
                                    && x < self.render.selection_box_br[X]
                                    && y > self.render.selection_box_tl[Y]
                                    && y < self.render.selection_box_br[Y]
                                {
                                    self.select_add(i, data);
                                }
                            }
                            data += 64;
                        }
                    } else if self.render.selection_close_type == BORDER_CROSS_HAIRS
                        && self.render.selection_view != VIEW_3D_XYZ
                    {
                        if mode & 15 != 1 && mode != 38 {
                            if let Some((t1, t2, t3)) =
                                self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                            {
                                self.mem.set_f32(SELECT_CENTER_XYZ, t1);
                                self.mem.set_f32(SELECT_CENTER_XYZ + 4, t2);
                                self.mem.set_f32(SELECT_CENTER_XYZ + 8, t3);
                            }
                        } else {
                            if self.render.selection_view == VIEW_TOP_XY {
                                if let Some((t4, t5, _)) =
                                    self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                                {
                                    self.mem.set_f32(SELECT_CENTER_XYZ, t4);
                                    self.mem.set_f32(SELECT_CENTER_XYZ + 4, t5);
                                }
                            } else if self.render.selection_view == VIEW_FRONT_XZ {
                                if let Some((t6, _, t7)) =
                                    self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                                {
                                    self.mem.set_f32(SELECT_CENTER_XYZ, t6);
                                    self.mem.set_f32(SELECT_CENTER_XYZ + 8, t7);
                                }
                            } else {
                                if let Some((_, t8, t9)) =
                                    self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                                {
                                    self.mem.set_f32(SELECT_CENTER_XYZ + 4, t8);
                                    self.mem.set_f32(SELECT_CENTER_XYZ + 8, t9);
                                }
                            }
                            if self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT] {
                                // Snapped to nearest quarter foot...
                                self.mem.set_f32(
                                    SELECT_CENTER_XYZ,
                                    (self.mem.f32(SELECT_CENTER_XYZ) * 4.0) as i32 as f32 * 0.25,
                                );
                                self.mem.set_f32(
                                    SELECT_CENTER_XYZ + 4,
                                    (self.mem.f32(SELECT_CENTER_XYZ + 4) * 4.0) as i32 as f32 * 0.25,
                                );
                                self.mem.set_f32(
                                    SELECT_CENTER_XYZ + 8,
                                    (self.mem.f32(SELECT_CENTER_XYZ + 8) * 4.0) as i32 as f32 * 0.25,
                                );
                            }
                        }
                        if mode & 15 == 13 {
                            // Movement offset mode...
                            self.mem.set_f32(frame_data + 3, self.mem.f32(SELECT_CENTER_XYZ));
                            self.mem.set_f32(frame_data + 7, self.mem.f32(SELECT_CENTER_XYZ + 4));
                            if self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT] {
                                // Snap to 0 on x axis...
                                self.mem.set_f32(frame_data + 3, 0.0);
                            }
                        }
                        self.select_update_xyz();
                    } else if self.render.selection_close_type == BORDER_POINT_PICK {
                        let mut best_vertex: u16 = 65535;
                        let mut best_depth: f32 = 99999.0;
                        if mode & 15 >= 6 {
                            // Selecting joints
                            data = joint_position_data;
                            j = 12;
                            k = num_joint;
                        } else {
                            // Selecting vertices
                            data = vertex_data;
                            j = 64;
                            k = num_vertex;
                        }

                        // Look through the coordinates
                        for i in 0..k {
                            if !self.select_inlist(i) {
                                // Check hidden flag...
                                let mut found_connection = true;
                                if j == 64 && self.mem[data + 63] != 0 {
                                    found_connection = false;
                                }
                                if found_connection {
                                    (x, y, d) = self.render_get_point_xyd(
                                        self.mem.f32(data),
                                        self.mem.f32(data + 4),
                                        self.mem.f32(data + 8),
                                    );
                                    x -= self.input.mouse_x;
                                    y -= self.input.mouse_y;
                                    x = sqrt(x * x + y * y);
                                    if x < 5.0 && d < best_depth {
                                        best_depth = d;
                                        best_vertex = i;
                                        best_data = data;
                                    }
                                }
                            }
                            data += j as u32;
                        }
                        if best_vertex != 65535 {
                            self.select_add(best_vertex, best_data);
                        }
                    } else if self.render.selection_close_type == BORDER_MOVE
                        && self.render.selection_view != VIEW_3D_XYZ
                    {
                        if self.render.select_move_on {
                            if let Some((t10, t11, t12)) =
                                self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                            {
                                self.mem.set_f32(SELECT_OFFSET_XYZ, t10);
                                self.mem.set_f32(SELECT_OFFSET_XYZ + 4, t11);
                                self.mem.set_f32(SELECT_OFFSET_XYZ + 8, t12);
                            }
                            self.render_model_move();
                            if mode & 15 == 8 && self.render.select_num > 0 {
                                self.render_fix_model_to_bone_length(start_data, frame, 9999);
                            }
                        } else {
                            if let Some((t13, t14, t15)) =
                                self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y)
                            {
                                self.mem.set_f32(SELECT_CENTER_XYZ, t13);
                                self.mem.set_f32(SELECT_CENTER_XYZ + 4, t14);
                                self.mem.set_f32(SELECT_CENTER_XYZ + 8, t15);
                            }
                            self.select_update_xyz();
                            if (mode & 15) < 6 {
                                for i in 0..self.render.select_num {
                                    self.render_attach_vertex_to_bone(
                                        start_data,
                                        frame,
                                        self.render.select_list[i as usize],
                                    );
                                    self.render_crunch_vertex(
                                        start_data,
                                        frame,
                                        self.render.select_list[i as usize],
                                        true,
                                        0,
                                    );
                                }
                            } else {
                                if !self.input.key_down[SCANCODE_LSHIFT] && !self.input.key_down[SCANCODE_RSHIFT] {
                                    {
                                        self.render.select_num = 0;
                                    }
                                }
                            }
                        }
                    } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_ALL {
                        data = vertex_data;
                        for i in 0..num_vertex {
                            if !self.select_inlist(i) && self.mem[data + 63] as i32 == 0 {
                                self.select_add(i, data);
                            }
                            data += 64;
                        }
                        self.render.selection_close_type = 0;
                    } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_INVERT {
                        data = vertex_data;
                        for i in 0..num_vertex {
                            if !self.select_inlist(i) {
                                if self.mem[data + 63] as i32 == 0 {
                                    self.select_add(i, data);
                                }
                            } else {
                                // Items with a NULL data get removed later
                                self.mem.set_u32(SELECT_DATA + self.render.select_index as u32 * 4, NULL);
                            }
                            data += 64;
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
                        // Flag all of our original vertices
                        for i in 0..self.render.select_num {
                            self.render.select_flag[i as usize] = 1;
                        }
                        // Look for any new vertices that are connected to an original vertex by means of a strip
                        data = vertex_data;
                        for i in 0..num_vertex {
                            if !self.select_inlist(i) && self.mem[data + 63] as i32 == 0 {
                                // Check if there's a connection
                                let mut found_connection = false;
                                best_data = texture_data;
                                for _m in 0..MAX_DDD_TEXTURE {
                                    let texture_mode = self.mem[best_data];
                                    best_data += 1;
                                    if texture_mode != 0 {
                                        best_data += 2;

                                        // Strips...
                                        num_primitive = self.mem.u16(best_data);
                                        best_data += 2;
                                        for _j in 0..num_primitive {
                                            let num_primitive_vertex = self.mem.u16(best_data);
                                            best_data += 2;
                                            let mut best_vertex: u16 = 0;
                                            let primitive_data = best_data;
                                            for _k in 0..num_primitive_vertex {
                                                let vertex = self.mem.u16(best_data);
                                                best_data += 4;
                                                if vertex == i {
                                                    best_vertex = 1;
                                                }
                                            }
                                            if best_vertex != 0 {
                                                best_data = primitive_data;
                                                for _k in 0..num_primitive_vertex {
                                                    let vertex = self.mem.u16(best_data);
                                                    best_data += 4;
                                                    if self.select_inlist(vertex)
                                                        && self.render.select_flag[self.render.select_index as usize]
                                                            != 0
                                                    {
                                                        found_connection = true;
                                                    }
                                                }
                                            }
                                        }

                                        // Skip fans...
                                        num_primitive = self.mem.u16(best_data);
                                        best_data += 2;
                                        for _j in 0..num_primitive {
                                            let num_primitive_vertex = self.mem.u16(best_data);
                                            best_data += 2;
                                            for _k in 0..num_primitive_vertex {
                                                best_data += 4;
                                            }
                                        }
                                    }
                                }
                                if found_connection {
                                    self.select_add(i, data);
                                    self.render.select_flag[self.render.select_num as usize - 1] = 0;
                                }
                            }
                            data += 64;
                        }
                        self.render.selection_close_type = 0;
                    }

                    // Show all of the vertices and their normals
                    data = vertex_data;
                    for i in 0..num_vertex {
                        // Check hidden flag...
                        if self.mem[data + 63] as i32 == 0 {
                            if (mode & 15) < 6 && self.select_inlist(i) {
                                // Selected vertex
                                if self.mem[data + 14] & 128 != 0 {
                                    // Anchor flag'd vertex...  !!!ANCHOR!!!
                                    self.display_marker(
                                        YELLOW,
                                        self.mem.f32(data),
                                        self.mem.f32(data + 4),
                                        self.mem.f32(data + 8),
                                        0.05,
                                    );
                                } else {
                                    // Normal selected vertex...
                                    self.display_marker(
                                        WHITE,
                                        self.mem.f32(data),
                                        self.mem.f32(data + 4),
                                        self.mem.f32(data + 8),
                                        0.05,
                                    );
                                }

                                // Do anchor switch key...  !!!ANCHOR!!!
                                if self.render.do_anchor_swap {
                                    self.mem[data + 14] += 128;
                                }
                            } else {
                                // Unselected vertex
                                if self.mem[data + 14] & 128 != 0 {
                                    // Anchor flag'd vertex...  !!!ANCHOR!!!
                                    self.display_marker(
                                        GOLD,
                                        self.mem.f32(data),
                                        self.mem.f32(data + 4),
                                        self.mem.f32(data + 8),
                                        0.05,
                                    );
                                } else {
                                    // Normal vertex...
                                    self.display_marker(
                                        GREEN,
                                        self.mem.f32(data),
                                        self.mem.f32(data + 4),
                                        self.mem.f32(data + 8),
                                        0.05,
                                    );
                                }
                            }
                            // Normal
                            display_start_line();
                            self.display_vertex(data);
                            display_vertex_xyz(
                                self.mem.f32(data) + self.mem.f32(data + 15) * 0.15,
                                self.mem.f32(data + 4) + self.mem.f32(data + 19) * 0.15,
                                self.mem.f32(data + 8) + self.mem.f32(data + 23) * 0.15,
                            );
                            display_end();
                        }
                        data += 64;
                    }
                    if self.render.do_anchor_swap {
                        self.render.do_anchor_swap = false;
                    }
                    // Display the crosshairs...
                    if (mode & 15 >= 1 && (mode & 15) <= 4) || mode & 15 == 6 {
                        self.display_marker(
                            WHITE,
                            self.mem.f32(SELECT_CENTER_XYZ),
                            self.mem.f32(SELECT_CENTER_XYZ + 4),
                            self.mem.f32(SELECT_CENTER_XYZ + 8),
                            500.00,
                        );
                    }
                    display_texture_on();
                }
                WIN_3D_BONE => {
                    // Show all of the joints
                    display_texture_off();
                    data = frame_data + 11;
                    let best_data = data;
                    data += num_bone as u32 * 24;
                    let joint_position_data = data;
                    // Show all of the bones
                    data = bone_data;
                    for _i in 0..num_bone {
                        if self.mem[data] == 0 {
                            self.display_color(WHITE);
                        } else {
                            self.display_color(INSTRUMENT_COLOR + (self.mem[data] & 7) as u32 * 4);
                        }
                        data += 1;
                        j = self.mem.u16(data);
                        data += 2;
                        k = self.mem.u16(data);
                        data += 2;
                        j = (j << 3) + (j << 2);
                        k = (k << 3) + (k << 2);
                        display_start_line();
                        self.display_vertex(joint_position_data + j as u32);
                        self.display_vertex(joint_position_data + k as u32);
                        display_end();
                        data += 4;
                    }
                    // Show all of the forward normals
                    self.display_color(GOLD);
                    data = bone_data;
                    for i in 0..num_bone {
                        data += 1;
                        j = self.mem.u16(data);
                        data += 2;
                        k = self.mem.u16(data);
                        data += 2;
                        j *= 12;
                        k *= 12;
                        let m = i * 24;
                        display_start_line();
                        x = 0.60 * self.mem.f32(joint_position_data + j as u32)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32);
                        y = 0.60 * self.mem.f32(joint_position_data + j as u32 + 4)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32 + 4);
                        let mut z = 0.60 * self.mem.f32(joint_position_data + j as u32 + 8)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        x = 0.50
                            * (self.mem.f32(joint_position_data + j as u32)
                                + self.mem.f32(joint_position_data + k as u32));
                        y = 0.50
                            * (self.mem.f32(joint_position_data + j as u32 + 4)
                                + self.mem.f32(joint_position_data + k as u32 + 4));
                        z = 0.50
                            * (self.mem.f32(joint_position_data + j as u32 + 8)
                                + self.mem.f32(joint_position_data + k as u32 + 8));
                        x += 0.25 * self.mem.f32(best_data + m as u32);
                        y += 0.25 * self.mem.f32(best_data + m as u32 + 4);
                        z += 0.25 * self.mem.f32(best_data + m as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        display_end();

                        display_start_line();
                        display_vertex_xyz(x, y, z);
                        x = 0.40 * self.mem.f32(joint_position_data + j as u32)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32);
                        y = 0.40 * self.mem.f32(joint_position_data + j as u32 + 4)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32 + 4);
                        z = 0.40 * self.mem.f32(joint_position_data + j as u32 + 8)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        display_end();
                        data += 4;
                    }

                    // Show all of the side normals
                    self.display_color(GOLD);
                    data = bone_data;
                    for i in 0..num_bone {
                        data += 1;
                        j = self.mem.u16(data);
                        data += 2;
                        k = self.mem.u16(data);
                        data += 2;
                        j *= 12;
                        k *= 12;
                        let m = i * 24 + 12;
                        display_start_line();
                        x = 0.60 * self.mem.f32(joint_position_data + j as u32)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32);
                        y = 0.60 * self.mem.f32(joint_position_data + j as u32 + 4)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32 + 4);
                        let mut z = 0.60 * self.mem.f32(joint_position_data + j as u32 + 8)
                            + 0.40 * self.mem.f32(joint_position_data + k as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        x = 0.50
                            * (self.mem.f32(joint_position_data + j as u32)
                                + self.mem.f32(joint_position_data + k as u32));
                        y = 0.50
                            * (self.mem.f32(joint_position_data + j as u32 + 4)
                                + self.mem.f32(joint_position_data + k as u32 + 4));
                        z = 0.50
                            * (self.mem.f32(joint_position_data + j as u32 + 8)
                                + self.mem.f32(joint_position_data + k as u32 + 8));
                        x += 0.25 * self.mem.f32(best_data + m as u32);
                        y += 0.25 * self.mem.f32(best_data + m as u32 + 4);
                        z += 0.25 * self.mem.f32(best_data + m as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        display_end();

                        display_start_line();
                        display_vertex_xyz(x, y, z);
                        x = 0.40 * self.mem.f32(joint_position_data + j as u32)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32);
                        y = 0.40 * self.mem.f32(joint_position_data + j as u32 + 4)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32 + 4);
                        z = 0.40 * self.mem.f32(joint_position_data + j as u32 + 8)
                            + 0.60 * self.mem.f32(joint_position_data + k as u32 + 8);
                        display_vertex_xyz(x, y, z);
                        display_end();
                        data += 4;
                    }

                    display_texture_on();
                }
                WIN_3D_BONE_UPDATE => {
                    if !self.render.select_move_on || mode & 15 != 0 {
                        self.render_bone_frame(base_model_data, bone_data, frame_data + 11);
                        self.render_pregenerate_normals(start_data, frame, 0);
                    }
                }
                WIN_3D_TEXVERTEX => {
                    // Show all of the texture vertices
                    display_texture_off();
                    data = tex_vertex_data;
                    for i in 0..num_tex_vertex {
                        x = self.mem.f32(data);
                        data += 4;
                        y = self.mem.f32(data);
                        data += 4;
                        x = x * self.script.script_window_scale * 25.0 + self.script.script_window_x;
                        y = y * self.script.script_window_scale * 25.0 + self.script.script_window_y;
                        if self.select_inlist(i) {
                            // Selected texture vertex
                            self.display_2d_marker(WHITE, x, y, 2.0);
                        } else {
                            // Unselected texture vertex
                            self.display_2d_marker(GREEN, x, y, 2.0);
                        }
                    }

                    // Select tex vertices on box close...
                    if self.render.selection_close_type == BORDER_SELECT {
                        data = tex_vertex_data;
                        for i in 0..num_tex_vertex {
                            x = self.mem.f32(data);
                            y = self.mem.f32(data + 4);
                            x = x * self.script.script_window_scale * 25.0 + self.script.script_window_x;
                            y = y * self.script.script_window_scale * 25.0 + self.script.script_window_y;
                            if !self.select_inlist(i)
                                && x > self.render.selection_box_tl[X] - 1.0
                                && x < self.render.selection_box_br[X] + 1.0
                                && y > self.render.selection_box_tl[Y] - 1.0
                                && y < self.render.selection_box_br[Y] + 1.0
                            {
                                self.select_add(i, data);
                            }
                            data += 8;
                        }
                    } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_ALL {
                        data = tex_vertex_data;
                        for i in 0..num_tex_vertex {
                            if !self.select_inlist(i) {
                                self.select_add(i, data);
                            }
                            data += 8;
                        }
                        self.render.selection_close_type = 0;
                    } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_INVERT {
                        data = tex_vertex_data;
                        for i in 0..num_tex_vertex {
                            if !self.select_inlist(i) {
                                self.select_add(i, data);
                            } else {
                                // Items with a NULL data get removed later
                                self.mem.set_u32(SELECT_DATA + self.render.select_index as u32 * 4, NULL);
                            }
                            data += 8;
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
                        // Flag all of our original vertices
                        for i in 0..self.render.select_num {
                            self.render.select_flag[i as usize] = 1;
                        }
                        // Look for any new vertices that are connected to an original vertex by means of a strip
                        data = tex_vertex_data;
                        for i in 0..num_tex_vertex {
                            if !self.select_inlist(i) {
                                // Check if there's a connection
                                let mut found_connection = false;
                                let mut best_data = texture_data;
                                for _m in 0..MAX_DDD_TEXTURE {
                                    let texture_mode = self.mem[best_data];
                                    best_data += 1;
                                    if texture_mode != 0 {
                                        best_data += 2;

                                        // Strips...
                                        num_primitive = self.mem.u16(best_data);
                                        best_data += 2;
                                        for _j in 0..num_primitive {
                                            let num_primitive_vertex = self.mem.u16(best_data);
                                            best_data += 2;
                                            let mut best_vertex: u16 = 0;
                                            let primitive_data = best_data;
                                            for _k in 0..num_primitive_vertex {
                                                best_data += 2;
                                                let vertex = self.mem.u16(best_data);
                                                best_data += 2;
                                                if vertex == i {
                                                    best_vertex = 1;
                                                }
                                            }
                                            if best_vertex != 0 {
                                                best_data = primitive_data;
                                                for _k in 0..num_primitive_vertex {
                                                    best_data += 2;
                                                    let vertex = self.mem.u16(best_data);
                                                    best_data += 2;
                                                    if self.select_inlist(vertex)
                                                        && self.render.select_flag[self.render.select_index as usize]
                                                            != 0
                                                    {
                                                        found_connection = true;
                                                    }
                                                }
                                            }
                                        }

                                        // Skip fans...
                                        num_primitive = self.mem.u16(best_data);
                                        best_data += 2;
                                        for _j in 0..num_primitive {
                                            let num_primitive_vertex = self.mem.u16(best_data);
                                            best_data += 2;
                                            for _k in 0..num_primitive_vertex {
                                                best_data += 4;
                                            }
                                        }
                                    }
                                }
                                if found_connection {
                                    self.select_add(i, data);
                                    self.render.select_flag[self.render.select_num as usize - 1] = 0;
                                }
                            }
                            data += 8;
                        }
                        self.render.selection_close_type = 0;
                    } else if self.render.selection_close_type == BORDER_MOVE {
                        if self.render.select_move_on {
                            self.mem.set_f32(
                                SELECT_OFFSET_XYZ,
                                (self.input.mouse_x - self.script.script_window_x)
                                    / (25.0 * self.script.script_window_scale),
                            );
                            self.mem.set_f32(
                                SELECT_OFFSET_XYZ + 4,
                                (self.input.mouse_y - self.script.script_window_y)
                                    / (25.0 * self.script.script_window_scale),
                            );
                            self.render_tex_move(true);
                        } else {
                            self.mem.set_f32(
                                SELECT_CENTER_XYZ,
                                (self.input.mouse_x - self.script.script_window_x)
                                    / (25.0 * self.script.script_window_scale),
                            );
                            self.mem.set_f32(
                                SELECT_CENTER_XYZ + 4,
                                (self.input.mouse_y - self.script.script_window_y)
                                    / (25.0 * self.script.script_window_scale),
                            );
                            self.select_update_xy();
                        }
                        self.render.selection_close_type = 0;
                    } else if self.render.selection_close_type == BORDER_CROSS_HAIRS {
                        self.mem.set_f32(
                            SELECT_CENTER_XYZ,
                            (self.input.mouse_x - self.script.script_window_x)
                                / (25.0 * self.script.script_window_scale),
                        );
                        self.mem.set_f32(
                            SELECT_CENTER_XYZ + 4,
                            (self.input.mouse_y - self.script.script_window_y)
                                / (25.0 * self.script.script_window_scale),
                        );
                        self.render.selection_close_type = 0;
                    }

                    // Show all of the texture lines
                    self.display_color(GREEN);
                    for i in 0..MAX_DDD_TEXTURE {
                        let texture_mode = self.mem[texture_data];
                        texture_data += 1;
                        if texture_mode != 0 {
                            texture_data += 2;
                            // Strips...
                            if i == main_alpha as u16 {
                                // Main alpha used for TEXVERTEX mode to tell which texture is being drawn, so we know which lines to slap down...
                                num_primitive = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _j in 0..num_primitive {
                                    let num_primitive_vertex = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    display_start_line_loop();
                                    for _k in 0..num_primitive_vertex {
                                        texture_data += 2;
                                        let tex_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        x = self.mem.f32(tex_vertex_data + ((tex_vertex as u32) << 3));
                                        y = self.mem.f32(tex_vertex_data + 4 + ((tex_vertex as u32) << 3));
                                        x = x * self.script.script_window_scale * 25.0 + self.script.script_window_x;
                                        y = y * self.script.script_window_scale * 25.0 + self.script.script_window_y;
                                        display_vertex_xyz(x, y, 0.0);
                                    }
                                    display_end();
                                }
                            } else {
                                num_primitive = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _j in 0..num_primitive {
                                    let num_primitive_vertex = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _k in 0..num_primitive_vertex {
                                        texture_data += 4;
                                    }
                                }
                            }

                            // Fans...
                            num_primitive = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _j in 0..num_primitive {
                                let num_primitive_vertex = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _k in 0..num_primitive_vertex {
                                    texture_data += 4;
                                }
                            }
                        }
                    }
                    display_texture_on();
                }
                WIN_3D_SKIN_FROM_CAMERA => {
                    break 'sw1;
                }
                WIN_3D_MODEL => {
                    let texture_data_start = texture_data;

                    // Draw all visible cartoon lines (for solid characters)
                    // !!!BAD!!!
                    // !!!BAD!!!  Optimize this!!!  Especially with vertex = ((blah))...  data = vertex_data + (vertex<<6)...  No need to do first assignment...
                    // !!!BAD!!!
                    // Draw the character model
                    let color_argument = self.mem.u32(texture_file_data_block + 16);
                    for i in 0..MAX_DDD_TEXTURE {
                        let texture_mode = self.mem[texture_data];
                        texture_data += 1;
                        if texture_mode != 0 {
                            // Funky thing to make layer'd triangles not blip - since we don't do multitexturing...
                            display_depth_layer(i as i32);

                            let texture_flags = self.mem[texture_data];
                            texture_data += 1;
                            let texture_alpha = self.mem[texture_data];
                            texture_data += 1;

                            // Tell the graphics card which texture we're gonna use...
                            if petrify {
                                // Use the petrify texture...
                                if texture_flags & RENDER_ENVIRO_FLAG != 0 {
                                    // DWhite.RGB...
                                    display_pick_texture(self.display.texture_petrify);
                                } else if self.mem.u32(texture_file_data_block) == NULL {
                                    // Shouldn't happen...
                                    display_pick_texture(0);
                                } else {
                                    if self.mem.u32(self.mem.u32(texture_file_data_block) + 2)
                                        == self.display.texture_armor
                                    {
                                        // Use the stone armor texture...
                                        display_pick_texture(self.display.texture_armorst);
                                    } else {
                                        // Use the actual texture...  Okay for things like eyes that don't have
                                        // any color to 'em...
                                        display_pick_texture(self.mem.u32(self.mem.u32(texture_file_data_block) + 2));
                                    }
                                }
                            } else {
                                // Use the model's texture...
                                if self.mem.u32(texture_file_data_block) == NULL {
                                    // Shouldn't happen...
                                    display_pick_texture(0);
                                } else {
                                    display_pick_texture(self.mem.u32(self.mem.u32(texture_file_data_block) + 2));
                                }
                            }

                            // Check color flags...
                            if texture_flags & RENDER_COLOR_FLAG != 0 {
                                if petrify {
                                    self.mem[COLOR_TEMP] = 163;
                                    self.mem[COLOR_TEMP + 1] = 147;
                                    self.mem[COLOR_TEMP + 2] = 126;
                                } else {
                                    self.mem[COLOR_TEMP] = (color_argument >> 16) as u8;
                                    self.mem[COLOR_TEMP + 1] = (color_argument >> 8) as u8;
                                    self.mem[COLOR_TEMP + 2] = color_argument as u8;
                                }
                            } else {
                                self.mem[COLOR_TEMP] = 255;
                                self.mem[COLOR_TEMP + 1] = 255;
                                self.mem[COLOR_TEMP + 2] = 255;
                            }

                            // Check transparency flags...
                            if texture_flags & RENDER_LIGHT_FLAG != 0 {
                                display_blend_light();
                                self.mem[COLOR_TEMP + 3] = ((main_alpha as i32 * texture_alpha as i32) >> 8) as u8;
                                self.display_color_alpha(COLOR_TEMP);
                            } else {
                                // Tint the object's color by the lighting values we setup earlier...
                                self.mem[COLOR_TEMP] = ((self.mem[COLOR_TEMP] as i32
                                    * self.render.global_render_light_color_rgb[0] as i32)
                                    >> 8) as u8;
                                self.mem[COLOR_TEMP + 1] = ((self.mem[COLOR_TEMP + 1] as i32
                                    * self.render.global_render_light_color_rgb[1] as i32)
                                    >> 8) as u8;
                                self.mem[COLOR_TEMP + 2] = ((self.mem[COLOR_TEMP + 2] as i32
                                    * self.render.global_render_light_color_rgb[2] as i32)
                                    >> 8) as u8;
                                if main_alpha < 255 || texture_alpha < 255 {
                                    if texture_alpha < 255 {
                                        display_zbuffer_write_off();
                                    }
                                    display_blend_trans();
                                    self.mem[COLOR_TEMP + 3] = ((main_alpha as i32 * texture_alpha as i32) >> 8) as u8;
                                    if texture_flags & RENDER_EYE_FLAG != 0 {
                                        // Make eyes always bright, regardless of invisibility amount...
                                        self.mem[COLOR_TEMP + 3] = ((255 + self.mem[COLOR_TEMP + 3] as i32) >> 1) as u8;
                                    }
                                    self.display_color_alpha(COLOR_TEMP);
                                } else {
                                    display_blend_off();
                                    self.display_color(COLOR_TEMP);
                                }
                            }

                            // Are we doing paperdoll style transparency?
                            if texture_flags & RENDER_PAPER_FLAG != 0 {
                                display_paperdoll_on();
                            }

                            // Figure out if we're not culling...
                            if texture_flags & RENDER_NOCULL_FLAG != 0 {
                                display_cull_off();
                            }

                            // Which type of texturing are we doing?
                            if texture_flags & RENDER_ENVIRO_FLAG != 0 {
                                // Environment mapped...
                                let texture_matrix = ROTATE_ENVIRO_MATRIX;

                                // Are we doing cartoon (positional) lighting?
                                if texture_flags & RENDER_CARTOON_FLAG != 0 {
                                    // Pan around texture to simulate light direction...
                                    start_xy[X] = self.render.global_render_light_offset_xy[X];
                                    start_xy[Y] = self.render.global_render_light_offset_xy[Y];
                                } else {
                                    // Simple texture map...
                                    start_xy[X] = 0.5;
                                    start_xy[Y] = 0.5;
                                }

                                // Strips...
                                num_primitive = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _j in 0..num_primitive {
                                    let num_primitive_vertex = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    display_start_strip();
                                    for _k in 0..num_primitive_vertex {
                                        let vertex = self.mem.u16(texture_data);
                                        texture_data += 4;
                                        data = vertex_data + ((vertex as u32) << 6);
                                        self.mem.set_f32(
                                            texpos_xy,
                                            self.mem.f32(data + 15) * self.mem.f32(texture_matrix)
                                                + self.mem.f32(data + 19) * self.mem.f32(texture_matrix + 4)
                                                + self.mem.f32(data + 23) * self.mem.f32(texture_matrix + 8)
                                                + start_xy[X],
                                        );
                                        self.mem.set_f32(
                                            texpos_xy + 4,
                                            self.mem.f32(data + 15) * self.mem.f32(texture_matrix + 12)
                                                + self.mem.f32(data + 19) * self.mem.f32(texture_matrix + 16)
                                                + self.mem.f32(data + 23) * self.mem.f32(texture_matrix + 20)
                                                + start_xy[Y],
                                        );
                                        self.display_texpos(texpos_xy);
                                        self.display_vertex(data);
                                    }
                                    display_end();
                                }

                                // Fans...
                                num_primitive = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _j in 0..num_primitive {
                                    let num_primitive_vertex = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    display_start_fan();
                                    for _k in 0..num_primitive_vertex {
                                        let vertex = self.mem.u16(texture_data);
                                        texture_data += 4;
                                        data = vertex_data + ((vertex as u32) << 6);
                                        self.mem.set_f32(
                                            texpos_xy,
                                            self.mem.f32(data + 15) * self.mem.f32(texture_matrix)
                                                + self.mem.f32(data + 19) * self.mem.f32(texture_matrix + 4)
                                                + self.mem.f32(data + 23) * self.mem.f32(texture_matrix + 8)
                                                + start_xy[X],
                                        );
                                        self.mem.set_f32(
                                            texpos_xy + 4,
                                            self.mem.f32(data + 15) * self.mem.f32(texture_matrix + 12)
                                                + self.mem.f32(data + 19) * self.mem.f32(texture_matrix + 16)
                                                + self.mem.f32(data + 23) * self.mem.f32(texture_matrix + 20)
                                                + start_xy[Y],
                                        );
                                        self.display_texpos(texpos_xy);
                                        self.display_vertex(data);
                                    }
                                    display_end();
                                }
                            } else {
                                // Non-enviroment map'd textured...
                                if texture_flags & RENDER_EYE_FLAG != 0 {
                                    // Texture is an eye texture...  That means its tex vertex locations are offset by the
                                    // eye_quad_xy thing...
                                    if texture_flags & RENDER_CARTOON_FLAG != 0 {
                                        if texture_flags & RENDER_NO_LINE_FLAG != 0 {
                                            // Quick quads animation (for gears)...
                                            start_xy[X] = self.render.eye_quad_xy[(eye_frame >> 1 & 3) as usize][X];
                                            start_xy[Y] = self.render.eye_quad_xy[(eye_frame >> 1 & 3) as usize][Y];
                                        } else {
                                            // Smoothly scrolling texture...
                                            start_xy[X] = 0.0;
                                            start_xy[Y] = eye_frame as f32 * 0.03125;
                                        }
                                    } else {
                                        // Normal bounced animation...  0, 1, 2, 3, 2, 1...
                                        eye_frame &= 31;
                                        start_xy[X] = self.render.eye_quad_xy
                                            [self.render.eye_frame_quad[eye_frame as usize] as usize][X];
                                        start_xy[Y] = self.render.eye_quad_xy
                                            [self.render.eye_frame_quad[eye_frame as usize] as usize][Y];
                                    }
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_strip();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            let tex_vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            data = tex_vertex_data + ((tex_vertex as u32) << 3);
                                            self.mem.set_f32(texpos_xy, self.mem.f32(data) + start_xy[X]);
                                            data += 4;
                                            self.mem.set_f32(texpos_xy + 4, self.mem.f32(data) + start_xy[Y]);
                                            self.display_texpos(texpos_xy);
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.display_vertex(data);
                                        }
                                        display_end();
                                    }

                                    // Fans...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_fan();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            let tex_vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            data = tex_vertex_data + ((tex_vertex as u32) << 3);
                                            self.mem.set_f32(texpos_xy, self.mem.f32(data) + start_xy[X]);
                                            data += 4;
                                            self.mem.set_f32(texpos_xy + 4, self.mem.f32(data) + start_xy[Y]);
                                            self.display_texpos(texpos_xy);
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.display_vertex(data);
                                        }
                                        display_end();
                                    }
                                } else {
                                    // Just a normal simple, everyday texture...
                                    // Strips...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_strip();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            let tex_vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            data = tex_vertex_data + ((tex_vertex as u32) << 3);
                                            self.display_texpos(data);
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.display_vertex(data);
                                        }
                                        display_end();
                                    }

                                    // Fans...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_fan();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            let tex_vertex = self.mem.u16(texture_data);
                                            texture_data += 2;
                                            data = tex_vertex_data + ((tex_vertex as u32) << 3);
                                            self.display_texpos(data);
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.display_vertex(data);
                                        }
                                        display_end();
                                    }
                                }
                            }

                            // Turn culling back on...
                            if texture_flags & RENDER_NOCULL_FLAG != 0 {
                                display_cull_on();
                            }

                            // Turn paperdoll off...
                            if texture_flags & RENDER_PAPER_FLAG != 0 {
                                display_paperdoll_off();
                            }

                            // Turn z writes back on...
                            if texture_flags & RENDER_LIGHT_FLAG == 0 && texture_alpha < 255 {
                                display_zbuffer_write_on();
                            }
                        }
                        texture_file_data_block += 4;
                    }
                    if self.display.line_mode & 1 != 0 {
                        texture_data = texture_data_start;
                        display_texture_off();
                        display_cull_frontface();
                        display_blend_off();
                        self.display_color(LINE_COLOR);
                        for i in 0..MAX_DDD_TEXTURE {
                            let texture_mode = self.mem[texture_data];
                            texture_data += 1;
                            if texture_mode != 0 {
                                // Funky thing to make layer'd triangles not blip - since we don't do multitexturing...
                                display_depth_layer(i as i32);

                                let texture_flags = self.mem[texture_data];
                                texture_data += 1;
                                texture_data += 1;

                                // Which type of texturing are we doing?
                                if texture_flags & RENDER_NO_LINE_FLAG != 0 {
                                    // We're just skipping this texture...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        texture_data += 4 * num_primitive_vertex as u32;
                                    }
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        texture_data += 4 * num_primitive_vertex as u32;
                                    }
                                } else {
                                    // Draw all of the silly backface things...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_strip();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 4;
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.mem.set_f32(
                                                distance_xyz,
                                                self.mem.f32(data) + self.mem.f32(data + 15) * cartoon_line_size,
                                            );
                                            self.mem.set_f32(
                                                distance_xyz + 4,
                                                self.mem.f32(data + 4)
                                                    + self.mem.f32(data + 15 + 4) * cartoon_line_size,
                                            );
                                            self.mem.set_f32(
                                                distance_xyz + 8,
                                                self.mem.f32(data + 8)
                                                    + self.mem.f32(data + 15 + 8) * cartoon_line_size,
                                            );
                                            self.display_vertex(distance_xyz);
                                        }
                                        display_end();
                                    }

                                    // Fans...
                                    num_primitive = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    for _j in 0..num_primitive {
                                        let num_primitive_vertex = self.mem.u16(texture_data);
                                        texture_data += 2;
                                        display_start_fan();
                                        for _k in 0..num_primitive_vertex {
                                            let vertex = self.mem.u16(texture_data);
                                            texture_data += 4;
                                            data = vertex_data + ((vertex as u32) << 6);
                                            self.mem.set_f32(
                                                distance_xyz,
                                                self.mem.f32(data) + self.mem.f32(data + 15) * cartoon_line_size,
                                            );
                                            self.mem.set_f32(
                                                distance_xyz + 4,
                                                self.mem.f32(data + 4)
                                                    + self.mem.f32(data + 15 + 4) * cartoon_line_size,
                                            );
                                            self.mem.set_f32(
                                                distance_xyz + 8,
                                                self.mem.f32(data + 8)
                                                    + self.mem.f32(data + 15 + 8) * cartoon_line_size,
                                            );
                                            self.display_vertex(distance_xyz);
                                        }
                                        display_end();
                                    }
                                }
                            }
                        }
                        display_texture_on();
                        display_cull_on();
                    }

                    // Draw all triangle lines (T key in modeler)...
                    if DEVTOOL && self.render.triangle_lines != 0 {
                        self.display_color(RED);
                        display_texture_off();
                        texture_data = texture_data_start;
                        for _i in 0..MAX_DDD_TEXTURE {
                            let texture_mode = self.mem[texture_data];
                            texture_data += 1;
                            if texture_mode != 0 {
                                texture_data += 2;

                                // Strips...
                                num_primitive = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _j in 0..num_primitive {
                                    let num_primitive_vertex = self.mem.u16(texture_data);
                                    texture_data += 2;
                                    display_start_line_loop();
                                    for _k in 0..num_primitive_vertex {
                                        let vertex = self.mem.u16(texture_data);
                                        texture_data += 4;
                                        data = vertex_data + ((vertex as u32) << 6);
                                        self.display_vertex(data);
                                    }
                                    display_end();
                                }

                                // Skip fans
                                texture_data += 2;
                            }
                        }
                        display_end();
                        display_texture_on();
                    }
                }
                _ => {}
            }
        }
        self.mem.leave(stack);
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
        character_data: Ptr,
        mut main_alpha: u8,
        scale: f32,
        z: f32,
    ) {
        let stack = self.mem.enter();
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        let x = self.mem.f32(character_data);
        let y = self.mem.f32(character_data + 4);
        self.mem.set_f32(vertex_xyz + 8, z + SHADOW_Z_CORRECTION);
        main_alpha = ((main_alpha as i32 * self.mem[character_data + 79] as i32) >> 8) as u8; // Modulate by character alpha...
        let mut frame = self.mem.u16(character_data + 178);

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
                    (self.mem.f32(character_data + 108) * self.mem.f32(data)
                        + self.mem.f32(character_data + 120) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.f32(character_data + 112) * self.mem.f32(data)
                        + self.mem.f32(character_data + 124) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 0.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.f32(character_data + 108) * self.mem.f32(data)
                        + self.mem.f32(character_data + 120) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.f32(character_data + 112) * self.mem.f32(data)
                        + self.mem.f32(character_data + 124) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(1.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.f32(character_data + 108) * self.mem.f32(data)
                        + self.mem.f32(character_data + 120) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.f32(character_data + 112) * self.mem.f32(data)
                        + self.mem.f32(character_data + 124) * self.mem.f32(data + 4))
                        * scale
                        + y,
                );
                self.display_vertex(vertex_xyz);
                data += 8;

                display_texpos_xy(0.0, 1.0);
                self.mem.set_f32(
                    vertex_xyz,
                    (self.mem.f32(character_data + 108) * self.mem.f32(data)
                        + self.mem.f32(character_data + 120) * self.mem.f32(data + 4))
                        * scale
                        + x,
                );
                self.mem.set_f32(
                    vertex_xyz + 4,
                    (self.mem.f32(character_data + 112) * self.mem.f32(data)
                        + self.mem.f32(character_data + 124) * self.mem.f32(data + 4))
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
    pub fn render_fill_temp_character_bone_number(&mut self, mut data: Ptr) {
        let data_start = data;

        data += 3;
        let num_base_model = self.mem[data];
        data += 3;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame: u16 = 0;
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let bone_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 6;
        let num_bone = self.mem.u16(base_model_data);

        // Find the bone numbers for named bones...  Left, Right, Left2, Right2, Saddle...
        for i in 0..8u16 {
            self.character.temp_character_bone_number[i as usize] = 255;
        }
        for i in 0..num_bone {
            self.character.temp_character_bone_number[(self.mem[bone_data + i as u32 * 9] & 7) as usize] = i as u8;
        }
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
