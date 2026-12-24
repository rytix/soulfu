// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Bones and joints of a model.

use crate::prelude::*;

impl Game {
    /// This function moves all of the joints, except exempt_joint, to make the bone lengths
    /// match the initial bone lengths.  My shoddy little inverse kinematics routine.
    pub fn render_fix_model_to_bone_length(&mut self, mut data: Ptr, frame: u16, exempt_joint: u16) {
        let stack = self.mem.enter();
        let end_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 2;
        data += 1;
        let detail_level: u8 = 0;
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
        data += 12;
        let joint_size_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let bone_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        if num_joint >= MAX_JOINT {
            self.mem.leave(stack);
            return;
        }
        let mut start_xyz: [f32; 3] = [0.0; 3];
        let mut joint: [u16; 2] = [0; 2];
        let mut joint_weight: [f32; 2] = [0.0; 2];
        let mut joint_movement_xyz: [[f32; 3]; 256] = [[0.0; 3]; 256];

        // Figure out bone movement...  Done interatively...
        for _i in 0..20u16 {
            // Clear joint movement vectors
            for j in 0..num_joint {
                joint_movement_xyz[j as usize][X] = 0.0;
                joint_movement_xyz[j as usize][Y] = 0.0;
                joint_movement_xyz[j as usize][Z] = 0.0;
            }

            // Fill in joint movement vectors
            for j in 0..num_bone {
                // Figure out bone/joint coordinates
                joint[0] = self.mem.u16(bone_data + 1 + j as u32 * 9);
                joint[1] = self.mem.u16(bone_data + 3 + j as u32 * 9);
                let desired_length = self.mem.f32(bone_data + 5 + j as u32 * 9);

                start_xyz[X] = self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[0] as u32 * 12);
                start_xyz[Y] = self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[0] as u32 * 12);
                start_xyz[Z] = self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[0] as u32 * 12);

                self.mem.set_f32(end_xyz, self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + joint[1] as u32 * 12));
                self.mem.set_f32(
                    end_xyz + 4,
                    self.mem.f32(frame_data + 11 + 4 + num_bone as u32 * 24 + joint[1] as u32 * 12),
                );
                self.mem.set_f32(
                    end_xyz + 8,
                    self.mem.f32(frame_data + 11 + 8 + num_bone as u32 * 24 + joint[1] as u32 * 12),
                );

                // Vector from bone start to bone end to find length...
                self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) - start_xyz[X]);
                self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) - start_xyz[Y]);
                self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) - start_xyz[Z]);
                let mut length = self.vector_length(end_xyz);
                if length < 0.001 {
                    length = 0.001;
                }

                // Figure out the movement...
                length = (length - desired_length) / length;
                self.mem.set_f32(end_xyz, self.mem.f32(end_xyz) * length);
                self.mem.set_f32(end_xyz + 4, self.mem.f32(end_xyz + 4) * length);
                self.mem.set_f32(end_xyz + 8, self.mem.f32(end_xyz + 8) * length);
                if exempt_joint == joint[0] {
                    // Only joint[1] should move
                    joint_movement_xyz[joint[1] as usize][X] = -self.mem.f32(end_xyz);
                    joint_movement_xyz[joint[1] as usize][Y] = -self.mem.f32(end_xyz + 4);
                    joint_movement_xyz[joint[1] as usize][Z] = -self.mem.f32(end_xyz + 8);
                } else if exempt_joint == joint[1] {
                    // Only joint[0] should move
                    joint_movement_xyz[joint[0] as usize][X] = self.mem.f32(end_xyz);
                    joint_movement_xyz[joint[0] as usize][Y] = self.mem.f32(end_xyz + 4);
                    joint_movement_xyz[joint[0] as usize][Z] = self.mem.f32(end_xyz + 8);
                } else {
                    // Split movement according to weight
                    joint_weight[0] = self.mem.f32(joint_size_data + joint[0] as u32 * 4);
                    joint_weight[1] = self.mem.f32(joint_size_data + joint[1] as u32 * 4);
                    if joint_weight[0] < JOINT_COLLISION_SCALE {
                        joint_weight[0] = JOINT_COLLISION_SCALE;
                    }
                    if joint_weight[1] < JOINT_COLLISION_SCALE {
                        joint_weight[1] = JOINT_COLLISION_SCALE;
                    }
                    let total_weight = joint_weight[0] + joint_weight[1];

                    joint_movement_xyz[joint[0] as usize][X] += self.mem.f32(end_xyz) * joint_weight[1] / total_weight;
                    joint_movement_xyz[joint[0] as usize][Y] +=
                        self.mem.f32(end_xyz + 4) * joint_weight[1] / total_weight;
                    joint_movement_xyz[joint[0] as usize][Z] +=
                        self.mem.f32(end_xyz + 8) * joint_weight[1] / total_weight;

                    joint_movement_xyz[joint[1] as usize][X] -= self.mem.f32(end_xyz) * joint_weight[0] / total_weight;
                    joint_movement_xyz[joint[1] as usize][Y] -=
                        self.mem.f32(end_xyz + 4) * joint_weight[0] / total_weight;
                    joint_movement_xyz[joint[1] as usize][Z] -=
                        self.mem.f32(end_xyz + 8) * joint_weight[0] / total_weight;
                }
            }

            // Apply the movement for each joint...
            for j in 0..num_joint {
                self.mem.set_f32(
                    frame_data + 11 + num_bone as u32 * 24 + j as u32 * 12,
                    self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + j as u32 * 12)
                        + (joint_movement_xyz[j as usize][X] * 0.50),
                );
                self.mem.set_f32(
                    frame_data + 11 + num_bone as u32 * 24 + 4 + j as u32 * 12,
                    self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + 4 + j as u32 * 12)
                        + (joint_movement_xyz[j as usize][Y] * 0.50),
                );
                self.mem.set_f32(
                    frame_data + 11 + num_bone as u32 * 24 + 8 + j as u32 * 12,
                    self.mem.f32(frame_data + 11 + num_bone as u32 * 24 + 8 + j as u32 * 12)
                        + (joint_movement_xyz[j as usize][Z] * 0.50),
                );
            }
        }
        self.mem.leave(stack);
    }

    /// This function rotates every bone that has both joints selected around its central
    /// axis.  Rotation of 0 means no rotation.  It makes a backup of the old rotation
    /// components, so the function can be undone, if undo_rotation is TRUE.
    pub fn render_rotate_bones(&mut self, mut data: Ptr, frame: u16, rotation: i8, undo_rotation: bool) {
        let data_start = data;

        data += 2;
        data += 1;
        let detail_level: u8 = 0;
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
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let mut bone_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 4;
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        frame_data += 11;

        if !undo_rotation {
            // Go through each bone, looking for selected joints...
            let frotation = rotation as f32 * 2.0 * PI / 256.0;
            let frotsin = sin(frotation);
            let frotcos = cos(frotation);
            for i in 0..num_bone {
                // Save the old data for an undo...
                self.render.old_front_xyz[i as usize][X] = self.mem.f32(frame_data);
                frame_data += 4;
                self.render.old_front_xyz[i as usize][Y] = self.mem.f32(frame_data);
                frame_data += 4;
                self.render.old_front_xyz[i as usize][Z] = self.mem.f32(frame_data);
                frame_data += 4;
                self.render.old_side_xyz[i as usize][X] = self.mem.f32(frame_data);
                frame_data += 4;
                self.render.old_side_xyz[i as usize][Y] = self.mem.f32(frame_data);
                frame_data += 4;
                self.render.old_side_xyz[i as usize][Z] = self.mem.f32(frame_data);
                frame_data += 4;

                // Is this a selected bone?
                if self.select_inlist(self.mem.u16(bone_data + 1)) && self.select_inlist(self.mem.u16(bone_data + 3)) {
                    // Generate new bone normals...
                    frame_data -= 24;
                    self.mem.set_f32(
                        frame_data,
                        self.render.old_front_xyz[i as usize][X] * frotcos
                            + self.render.old_side_xyz[i as usize][X] * frotsin,
                    );
                    frame_data += 4;
                    self.mem.set_f32(
                        frame_data,
                        self.render.old_front_xyz[i as usize][Y] * frotcos
                            + self.render.old_side_xyz[i as usize][Y] * frotsin,
                    );
                    frame_data += 4;
                    self.mem.set_f32(
                        frame_data,
                        self.render.old_front_xyz[i as usize][Z] * frotcos
                            + self.render.old_side_xyz[i as usize][Z] * frotsin,
                    );
                    frame_data += 4;
                    self.mem.set_f32(
                        frame_data,
                        -self.render.old_front_xyz[i as usize][X] * frotsin
                            + self.render.old_side_xyz[i as usize][X] * frotcos,
                    );
                    frame_data += 4;
                    self.mem.set_f32(
                        frame_data,
                        -self.render.old_front_xyz[i as usize][Y] * frotsin
                            + self.render.old_side_xyz[i as usize][Y] * frotcos,
                    );
                    frame_data += 4;
                    self.mem.set_f32(
                        frame_data,
                        -self.render.old_front_xyz[i as usize][Z] * frotsin
                            + self.render.old_side_xyz[i as usize][Z] * frotcos,
                    );
                    frame_data += 4;
                }
                bone_data += 9;
            }
        } else {
            // Go through each bone, restoring the old data...
            for i in 0..num_bone {
                // Save the old data for an undo...
                self.mem.set_f32(frame_data, self.render.old_front_xyz[i as usize][X]);
                frame_data += 4;
                self.mem.set_f32(frame_data, self.render.old_front_xyz[i as usize][Y]);
                frame_data += 4;
                self.mem.set_f32(frame_data, self.render.old_front_xyz[i as usize][Z]);
                frame_data += 4;
                self.mem.set_f32(frame_data, self.render.old_side_xyz[i as usize][X]);
                frame_data += 4;
                self.mem.set_f32(frame_data, self.render.old_side_xyz[i as usize][Y]);
                frame_data += 4;
                self.mem.set_f32(frame_data, self.render.old_side_xyz[i as usize][Z]);
                frame_data += 4;
            }
        }
    }

    /// This function regenerates bone normals, for when the joints move around...
    pub fn render_generate_bone_normals(&mut self, mut data: Ptr, frame: u16) {
        let stack = self.mem.enter();
        let bone_xyz = self.mem.alloca(12); // [f32; 3]
        let new_front_xyz = self.mem.alloca(12); // [f32; 3]
        let new_side_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 3;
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

        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;

        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut bone_data = self.rdy_read_ptr(data, data_start);
        let num_bone = self.mem.u16(bone_data + 6);
        bone_data = self.rdy_read_ptr(data + 16, data_start);

        let mut normal_data = frame_data + 11;
        let joint_position_data_start = normal_data + ((num_bone as u32) << 4) + ((num_bone as u32) << 3);
        let mut joint: [u16; 2] = [0; 2];
        // Make it not rotate in weird planes...
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!  Should only keep for main bones being moved...  Others may float around...  Maybe???
        // !!!BAD!!!
        // !!!BAD!!!
        for _i in 0..num_bone {
            // Front and side normals
            let front_xyz = normal_data;
            normal_data += 12;
            let side_xyz = normal_data;
            normal_data += 12;

            // Get the current bone vector...  Normalize it...
            joint[0] = self.mem.u16(bone_data + 1);
            joint[1] = self.mem.u16(bone_data + 3);
            bone_data += 9;
            let mut joint_position_data =
                joint_position_data_start + ((joint[1] as u32) << 3) + ((joint[1] as u32) << 2);
            self.mem.set_f32(bone_xyz, self.mem.f32(joint_position_data));
            self.mem.set_f32(bone_xyz + 4, self.mem.f32(joint_position_data + 4));
            self.mem.set_f32(bone_xyz + 8, self.mem.f32(joint_position_data + 8));
            joint_position_data = joint_position_data_start + ((joint[0] as u32) << 3) + ((joint[0] as u32) << 2);
            self.mem.set_f32(bone_xyz, self.mem.f32(bone_xyz) - self.mem.f32(joint_position_data));
            self.mem.set_f32(bone_xyz + 4, self.mem.f32(bone_xyz + 4) - self.mem.f32(joint_position_data + 4));
            self.mem.set_f32(bone_xyz + 8, self.mem.f32(bone_xyz + 8) - self.mem.f32(joint_position_data + 8));

            // Calculate new front normal by crossing side and bone
            self.cross_product(bone_xyz, side_xyz, new_front_xyz);
            let mut distance = self.vector_length(new_front_xyz);
            if distance > 0.00001 {
                self.mem.set_f32(new_front_xyz, self.mem.f32(new_front_xyz) / distance);
                self.mem.set_f32(new_front_xyz + 4, self.mem.f32(new_front_xyz + 4) / distance);
                self.mem.set_f32(new_front_xyz + 8, self.mem.f32(new_front_xyz + 8) / distance);
            } else {
                self.mem.set_f32(new_front_xyz + 4, 1.0);
            }

            // Calculate new side normal by crossing front and bone
            self.cross_product(bone_xyz, new_front_xyz, new_side_xyz);
            distance = self.vector_length(new_side_xyz);
            if distance > 0.00001 {
                self.mem.set_f32(new_side_xyz, self.mem.f32(new_side_xyz) / distance);
                self.mem.set_f32(new_side_xyz + 4, self.mem.f32(new_side_xyz + 4) / distance);
                self.mem.set_f32(new_side_xyz + 8, self.mem.f32(new_side_xyz + 8) / distance);
            } else {
                self.mem.set_f32(new_side_xyz, 1.0);
            }

            // Only apply changes if past a certain threshold...
            distance = f64::abs((self.mem.f32(side_xyz) - self.mem.f32(new_side_xyz)) as f64) as f32;
            distance += f64::abs((self.mem.f32(side_xyz + 4) - self.mem.f32(new_side_xyz + 4)) as f64) as f32;
            distance += f64::abs((self.mem.f32(side_xyz + 8) - self.mem.f32(new_side_xyz + 8)) as f64) as f32;
            distance += f64::abs((self.mem.f32(front_xyz) - self.mem.f32(new_front_xyz)) as f64) as f32;
            distance += f64::abs((self.mem.f32(front_xyz + 4) - self.mem.f32(new_front_xyz + 4)) as f64) as f32;
            distance += f64::abs((self.mem.f32(front_xyz + 8) - self.mem.f32(new_front_xyz + 8)) as f64) as f32;
            if distance > 0.01 {
                self.mem.set_f32(side_xyz, -self.mem.f32(new_side_xyz));
                self.mem.set_f32(side_xyz + 4, -self.mem.f32(new_side_xyz + 4));
                self.mem.set_f32(side_xyz + 8, -self.mem.f32(new_side_xyz + 8));
                self.mem.set_f32(front_xyz, self.mem.f32(new_front_xyz));
                self.mem.set_f32(front_xyz + 4, self.mem.f32(new_front_xyz + 4));
                self.mem.set_f32(front_xyz + 8, self.mem.f32(new_front_xyz + 8));
            }
        }
        self.mem.leave(stack);
    }

    /// This function sets the size of a given joint
    pub fn render_joint_size(&mut self, mut data: Ptr, frame: u16, joint: u16, size: u8) {
        let data_start = data;

        data += 3;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;

        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut joint_data = self.rdy_read_ptr(data, data_start);
        let num_joint = self.mem.u16(joint_data + 4);
        joint_data = self.rdy_read_ptr(data + 12, data_start);
        if joint < num_joint {
            joint_data += (joint as u32) << 2;
            self.mem.set_f32(joint_data, size as f32 * JOINT_COLLISION_SCALE);
        }
    }

    /// This function attaches a vertex to the nearest bone or nearest two bones...  Will
    /// not attach to special bones (weapon grips), unless there are no other options...
    pub fn render_attach_vertex_to_bone(&mut self, mut data: Ptr, frame: u16, vertex: u16) {
        let stack = self.mem.enter();
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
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
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let bone_data = self.rdy_read_ptr(data + 12, data_start);
        let num_vertex = self.mem.u16(base_model_data);
        base_model_data += 4;
        if vertex >= num_vertex {
            self.mem.leave(stack);
            return;
        }
        let mut num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        base_model_data += 2;

        // Figure out how many non-grip bones there are...
        let mut num_normal_bone: u16 = 0;
        for i in 0..num_bone {
            if self.mem[bone_data + i as u32 * 9] == 0 {
                num_normal_bone += 1;
            }
        }
        let mut vertex_xyz: [f32; 3] = [0.0; 3];

        // Figure out coordinates of current vertex (assume that it has been updated recently...)
        vertex_xyz[X] = self.mem.f32(base_model_data + ((vertex as u32) << 6));
        vertex_xyz[Y] = self.mem.f32(base_model_data + 4 + ((vertex as u32) << 6));
        vertex_xyz[Z] = self.mem.f32(base_model_data + 8 + ((vertex as u32) << 6));
        log!("INFO:   Attaching vertex...");
        log!("INFO:     Prior Actual = ({:.6}, {:.6}, {:.6})", vertex_xyz[X], vertex_xyz[Y], vertex_xyz[Z]);

        // Make a list of joint distances, then order 'em nearest first...
        let mut joint_xyz = frame_data + 11 + num_bone as u32 * 24;
        if num_joint > MAX_JOINT {
            num_joint = MAX_JOINT;
        }
        let mut joint_distance: [f32; 256] = [0.0; 256];
        for i in 0..num_joint {
            self.mem.set_f32(vector_xyz, self.mem.f32(joint_xyz) - vertex_xyz[X]);
            self.mem.set_f32(vector_xyz + 4, self.mem.f32(joint_xyz + 4) - vertex_xyz[Y]);
            self.mem.set_f32(vector_xyz + 8, self.mem.f32(joint_xyz + 8) - vertex_xyz[Z]);
            joint_distance[i as usize] = self.vector_length(vector_xyz);
            joint_xyz += 12;
        }
        let mut joint_order: [u8; 256] = [0; 256];
        for i in 0..num_joint {
            let mut k: u16 = 0; // Count of how many are before this one...
            let mut j: u16 = 0;
            while j < i {
                if joint_distance[i as usize] >= joint_distance[j as usize] {
                    k += 1;
                }
                j += 1;
            }
            j += 1; // Skip the current joint...  Don't compare with self...
            while j < num_joint {
                if joint_distance[i as usize] > joint_distance[j as usize] {
                    k += 1;
                }
                j += 1;
            }
            joint_order[k as usize] = i as u8;
        }

        // Find the nearest joint that's connected to another...
        let mut found_match: u8 = 0;
        let mut i: u16 = 0;
        let mut joint: u16 = 0;
        while found_match as i32 == 0 && i < num_joint {
            let j = joint_order[i as usize] as u16;
            let mut k: u16 = 0;
            while k < num_bone {
                if num_normal_bone > 0 {
                    if j == self.mem.u16(bone_data + 1 + k as u32 * 9)
                        || j == self.mem.u16(bone_data + 3 + k as u32 * 9)
                    {
                        // Only pick non-grip joints...
                        if self.mem[bone_data + k as u32 * 9] == 0 {
                            joint = j;
                            found_match = 1;
                            k = num_bone;
                        }
                    }
                } else {
                    if j == self.mem.u16(bone_data + 1 + k as u32 * 9)
                        || j == self.mem.u16(bone_data + 3 + k as u32 * 9)
                    {
                        // Pick any joint
                        joint = j;
                        found_match = 1;
                        k = num_bone;
                    }
                }
                k += 1;
            }
            i += 1;
        }
        log!("INFO:     Nearest joint with a bone is {}", joint);

        // Go through every joint after, looking for nearest 2 connected bones...
        if found_match != 0 {
            found_match = 0;
            while found_match < 2 && i < num_joint {
                let j = joint_order[i as usize] as u16;
                let mut k: u16 = 0;
                while k < num_bone {
                    if (joint == self.mem.u16(bone_data + 1 + k as u32 * 9)
                        || joint == self.mem.u16(bone_data + 3 + k as u32 * 9))
                        && (j == self.mem.u16(bone_data + 1 + k as u32 * 9)
                            || j == self.mem.u16(bone_data + 3 + k as u32 * 9))
                    {
                        // Only take non-grip bones...
                        if self.mem[bone_data + k as u32 * 9] == 0 || num_normal_bone == 0 {
                            // Record the bone...
                            self.mem[base_model_data + 12 + found_match as u32 + ((vertex as u32) << 6)] = k as u8;
                            log!("INFO:     Attached to bone {}", k);
                            found_match += 1;
                            k = num_bone;
                        }
                    }
                    k += 1;
                }
                i += 1;
            }
        }

        // If we only found one bone, force the weight to be full 255...
        if found_match == 1 {
            self.mem[base_model_data + 13 + ((vertex as u32) << 6)] =
                self.mem[base_model_data + 12 + ((vertex as u32) << 6)];
            self.mem[base_model_data + 14 + ((vertex as u32) << 6)] =
                127 | self.mem[base_model_data + 14 + ((vertex as u32) << 6)] & 128;
            // Max weight is 127...  Anchor bit is topmost...  !!!ANCHOR!!!
        }
        self.mem.leave(stack);
    }

    /// This function sets the working direction (a vector from one joint to another) for moving
    /// around joints for the modeler's g'nomify tool...
    pub fn render_gnomify_working_direction(&mut self, mut data: Ptr, frame: u16, joint_one: u16, joint_two: u16) {
        let data_start = data;

        // Default to 0, 0, 0 if we fail...
        self.render.global_gnomify_working_direction_xyz[X] = 0.0;
        self.render.global_gnomify_working_direction_xyz[Y] = 0.0;
        self.render.global_gnomify_working_direction_xyz[Z] = 0.0;

        // Read the RDY file's header...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let num_joint = self.mem.u16(data);
        data += 2;
        let num_bone = self.mem.u16(data);
        if joint_one >= num_joint || joint_two >= num_joint {
            return;
        }

        // Find the joints...
        frame_data += 11; // Skip bone_frame header...
        frame_data += 24 * num_bone as u32;
        let joint_one_xyz = frame_data + 12 * joint_one as u32;
        let joint_two_xyz = frame_data + 12 * joint_two as u32;

        // Find the vector...
        self.render.global_gnomify_working_direction_xyz[X] = self.mem.f32(joint_two_xyz) - self.mem.f32(joint_one_xyz);
        self.render.global_gnomify_working_direction_xyz[Y] =
            self.mem.f32(joint_two_xyz + 4) - self.mem.f32(joint_one_xyz + 4);
        self.render.global_gnomify_working_direction_xyz[Z] =
            self.mem.f32(joint_two_xyz + 8) - self.mem.f32(joint_one_xyz + 8);
    }

    /// This function offsets the specified joint's position by the working direction vector.
    /// Percent is used to scale the effect (0 is no effect, 100 is full effect).
    pub fn render_gnomify_affect_joint(&mut self, mut data: Ptr, frame: u16, joint: u16, percent: u8) {
        let data_start = data;

        // Read the RDY file's header...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let num_joint = self.mem.u16(data);
        data += 2;
        let num_bone = self.mem.u16(data);
        if joint >= num_joint {
            return;
        }

        // Find the joints...
        frame_data += 11; // Skip bone_frame header...
        frame_data += 24 * num_bone as u32;
        let joint_xyz = frame_data + 12 * joint as u32;

        // Apply the vector...
        let scale = percent as f32 * 0.01;
        self.mem.set_f32(
            joint_xyz,
            self.mem.f32(joint_xyz) + (self.render.global_gnomify_working_direction_xyz[X] * scale),
        );
        self.mem.set_f32(
            joint_xyz + 4,
            self.mem.f32(joint_xyz + 4) + (self.render.global_gnomify_working_direction_xyz[Y] * scale),
        );
        self.mem.set_f32(
            joint_xyz + 8,
            self.mem.f32(joint_xyz + 8) + (self.render.global_gnomify_working_direction_xyz[Z] * scale),
        );
    }

    /// This function moves a specified joint to be at the same exact position as the given vertex...
    /// Useful for adding weapon bones to models after they've been animated (because I was too lazy
    /// to do it the right way in the first place)...  Assumes last 4 vertices and last 4 joints...
    pub fn render_joint_from_vertex_location(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        // Default to 0, 0, 0 if we fail...
        self.render.global_gnomify_working_direction_xyz[X] = 0.0;
        self.render.global_gnomify_working_direction_xyz[Y] = 0.0;
        self.render.global_gnomify_working_direction_xyz[Z] = 0.0;

        // Read the RDY file's header...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data = self.rdy_read_ptr(data, data_start);
        let num_vertex = self.mem.u16(data);
        data += 4;
        let num_joint = self.mem.u16(data);
        data += 2;
        let num_bone = self.mem.u16(data);
        data += 2;
        let vertex_data = data;
        if num_joint < 4 || num_vertex < 4 {
            return;
        }
        let mut joint = num_joint - 4;
        let mut vertex = num_vertex - 4;
        frame_data += 11; // Skip bone_frame header...
        frame_data += 24 * num_bone as u32;

        for _i in 0..4u16 {
            // Find the vertex location...
            let vertex_xyz = vertex_data + 64 * vertex as u32;

            // Find the joint location...
            let joint_xyz = frame_data + 12 * joint as u32;

            // Modify the joint location...
            self.mem.set_f32(joint_xyz, self.mem.f32(vertex_xyz));
            self.mem.set_f32(joint_xyz + 4, self.mem.f32(vertex_xyz + 4));
            self.mem.set_f32(joint_xyz + 8, self.mem.f32(vertex_xyz + 8));
            joint += 1;
            vertex += 1;
        }
    }

    /// This function sets the id of a given bone.  If the id is non-zero, the length is set
    /// to 1.0f, as it's being used as a weapon grip or a saddle.
    pub fn render_bone_id(&mut self, mut data: Ptr, frame: u16, joint_one: u16, joint_two: u16, bone_id: u8) -> bool {
        let data_start = data;

        let flags = self.mem.u16(data);
        data += 2;
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            return false;
        }
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let frame_data = self.mem.u32(frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let mut bone_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 6;
        let num_bone = self.mem.u16(base_model_data);

        // Look for a matching joint pair
        let mut i: u16 = 0;
        while i < num_bone {
            if (joint_one == self.mem.u16(bone_data + 1) || joint_one == self.mem.u16(bone_data + 3))
                && (joint_two == self.mem.u16(bone_data + 1) || joint_two == self.mem.u16(bone_data + 3))
            {
                // Write the ID and length
                self.mem[bone_data] = bone_id;
                if bone_id != 0 {
                    self.mem.set_f32(bone_data + 5, 1.0);
                }
                i = num_bone;
            }
            bone_data += 9;
            i += 1;
        }

        true
    }

    /// This function adds a bone to a given model.  Returns TRUE if it worked.  If insert_bone
    /// is FALSE, the function removes a bone instead.  Recalculates all vertex attachments
    /// afterwards.
    pub fn render_insert_bone(
        &mut self,
        mut data: Ptr,
        frame: u16,
        mut joint_one: u16,
        joint_two: u16,
        insert_bone: bool,
        bone_id: u8,
    ) -> bool {
        let data_start = data;

        let single_joint;
        let start_data = data;
        let flags = self.mem.u16(data);
        data += 2;
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            return false;
        }
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let mut frame_data = self.mem.u32(frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let mut bone_data = self.rdy_read_ptr(data + 12, data_start);

        let num_vertex = self.mem.u16(base_model_data);
        base_model_data += 2;
        base_model_data += 2;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let mut num_bone = self.mem.u16(base_model_data);
        base_model_data += 2;
        let mut j: u16;
        let mut amount_to_add: i32 = 0;
        let mut remove_bone: [bool; 256] = [false; 256];
        let mut removed_all_bones: bool = false;
        if insert_bone {
            // Insert the bone
            if joint_one >= num_joint {
                return false;
            }
            if joint_two >= num_joint {
                return false;
            }
            if num_bone == 255 {
                return false;
            }

            // Go through all frame data looking for matching base models to add bone normals...
            for i in 0..num_bone_frame {
                frame_data = self.mem.u32(frame_data_start + i as u32 * BONE_FRAME_ENTRY_SIZE);
                j = self.mem[frame_data + 2] as u16; // Base model for this frame...
                if j == base_model as u16 {
                    // Need to update this frame...  Insert mocked up normals...
                    frame_data += 11;
                    frame_data += num_bone as u32 * 24;
                    if self.sdf_insert_data(frame_data, NULL, 24) {
                        // Put in the normal info...
                        self.mem.set_f32(frame_data, 0.0);
                        self.mem.set_f32(frame_data + 4, 1.0);
                        self.mem.set_f32(frame_data + 8, 0.0);
                        self.mem.set_f32(frame_data + 12, 1.0);
                        self.mem.set_f32(frame_data + 16, 0.0);
                        self.mem.set_f32(frame_data + 20, 0.0);

                        // Update frame data pointers...
                        j = i + 1;
                        while j < num_bone_frame {
                            self.mem.set_u32(
                                frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE,
                                self.mem.u32(frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE) + 24,
                            );
                            j += 1;
                        }
                    }
                }
            }

            bone_data += num_bone as u32 * 9;
            if self.sdf_insert_data(bone_data, NULL, 9) {
                // Write the ID and bone attachments
                self.mem[bone_data] = bone_id;
                self.mem.set_u16(bone_data + 1, joint_one);
                self.mem.set_u16(bone_data + 3, joint_two);

                // Update number of bones for this base model
                num_bone += 1;
                self.mem.set_u16(base_model_data - 2, num_bone);
                amount_to_add = 9;
            }
        } else {
            // Delete a bone which is described by a pair of joints, or delete all bones touching a single joint
            if joint_one >= num_joint && joint_two >= num_joint {
                return false;
            }
            single_joint = joint_one >= num_joint || joint_two >= num_joint;
            if single_joint && joint_one >= num_joint {
                joint_one = joint_two;
            }

            log!("INFO:   Prior bone list, Removing joint {}", joint_one);

            // Make a list of the bones we need to remove
            removed_all_bones = true;
            amount_to_add = 0;
            for i in 0..num_bone {
                remove_bone[i as usize] = false;
                log!(
                    "INFO:     Bone {}, Joint {} to {}",
                    i,
                    self.mem.u16(bone_data + i as u32 * 9 + 1),
                    self.mem.u16(bone_data + i as u32 * 9 + 3)
                );

                if single_joint {
                    if self.mem.u16(bone_data + i as u32 * 9 + 1) == joint_one
                        || self.mem.u16(bone_data + i as u32 * 9 + 3) == joint_one
                    {
                        if amount_to_add < num_bone as i32 - 1 {
                            remove_bone[i as usize] = true;
                            amount_to_add += 1;
                        } else {
                            log!("INFO:     Cannot remove bone {}", i);
                            removed_all_bones = false;
                        }
                    }
                } else {
                    if (self.mem.u16(bone_data + i as u32 * 9 + 1) == joint_one
                        && self.mem.u16(bone_data + i as u32 * 9 + 3) == joint_two)
                        || (self.mem.u16(bone_data + i as u32 * 9 + 3) == joint_one
                            && self.mem.u16(bone_data + i as u32 * 9 + 1) == joint_two)
                    {
                        if amount_to_add < num_bone as i32 - 1 {
                            remove_bone[i as usize] = true;
                            amount_to_add += 1;
                        } else {
                            log!("INFO:     Cannot remove bone {}", i);
                            removed_all_bones = false;
                        }
                    }
                }
            }

            // Go through all frame data looking for matching base models to remove bone normals...  Do backwards...
            for i in 0..num_bone_frame {
                frame_data = self.mem.u32(frame_data_start + i as u32 * BONE_FRAME_ENTRY_SIZE);
                j = self.mem[frame_data + 2] as u16; // Base model for this frame...
                if j == base_model as u16 {
                    // Need to update this frame...
                    amount_to_add = 0;
                    frame_data += 11;
                    frame_data += num_bone as u32 * 24;
                    j = num_bone;
                    while j > 0 {
                        j -= 1;
                        frame_data -= 24;
                        if remove_bone[j as usize] && self.sdf_insert_data(frame_data, NULL, -24) {
                            amount_to_add -= 24;
                        }
                    }

                    // Update frame data pointers...
                    j = i + 1;
                    while j < num_bone_frame {
                        self.mem.set_u32(
                            frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE,
                            self.mem.u32(frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE) + amount_to_add as u32,
                        );
                        j += 1;
                    }
                }
            }

            // Remove the bones we found earlier (do backwards to keep numbering correct)
            // Renumber joints if single_joint mode, because that only happens when a joint is removed...
            j = num_bone;
            bone_data += num_bone as u32 * 9;
            amount_to_add = 0;
            while j > 0 {
                j -= 1;
                bone_data -= 9;
                if remove_bone[j as usize] {
                    if self.sdf_insert_data(bone_data, NULL, -9) {
                        amount_to_add -= 9;
                        num_bone -= 1;
                    }
                } else if single_joint && removed_all_bones {
                    // Mark down higher numbered joints
                    if self.mem.u16(bone_data + 1) > joint_one {
                        self.mem.set_u16(bone_data + 1, self.mem.u16(bone_data + 1) + 65535);
                    }
                    if self.mem.u16(bone_data + 3) > joint_one {
                        self.mem.set_u16(bone_data + 3, self.mem.u16(bone_data + 3) + 65535);
                    }
                }
            }

            log!("INFO:   Removed {} bones", amount_to_add / -9);

            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            log!("INFO:   Final bone list, {} bones, Removed joint {}", num_bone, joint_one);
            for j in 0..num_bone {
                log!("INFO:     Bone {}, Joint {} to {}", j, self.mem.u16(bone_data + 1), self.mem.u16(bone_data + 3));
                bone_data += 9;
            }
            // !!!BAD!!!
            // !!!BAD!!!
            // !!!BAD!!!
            // Write the new number of bones...
            self.mem.set_u16(base_model_data - 2, num_bone);
            if amount_to_add == 0 && removed_all_bones {
                return true;
            }
        }

        if amount_to_add != 0 {
            // Update all base model pointers at start of file
            data += 16;
            base_model += 1;
            while base_model < num_base_model {
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                base_model += 1;
            }

            // Update bone frame pointers...
            for _i in 0..num_bone_frame {
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += BONE_FRAME_ENTRY_SIZE;
            }

            // Must recalculate vertex attachments and scalars...
            if insert_bone {
                num_bone -= 1;
                self.render_crunch_bone(start_data, frame, num_bone, 0);
            }
            self.render_generate_bone_normals(start_data, frame);
            for i in 0..num_vertex {
                self.render_attach_vertex_to_bone(start_data, frame, i);
                self.render_crunch_vertex(start_data, frame, i, true, 0);
            }
            return removed_all_bones;
        }
        false
    }

    /// This function adds a joint to a given model.  Returns TRUE if it worked.  If joint_xyz
    /// is NULL, the function removes a joint instead (and associated bones).
    pub fn render_insert_joint(
        &mut self,
        mut data: Ptr,
        frame: u16,
        joint_xyz: Ptr,
        joint_to_remove: u16,
        joint_size: u8,
    ) -> bool {
        let data_start = data;

        // Remove bones attached to joint, if we're deleting a joint...
        log!("INFO:   ");
        log!("INFO:   ");
        log!("INFO:   ");
        let start_data = data;
        let mut bone_delete_okay: bool = false;
        if joint_xyz == NULL {
            // Do up here so our pointers don't get messed up later...
            bone_delete_okay = self.render_insert_bone(start_data, frame, joint_to_remove, 1024, false, 0);
            if bone_delete_okay {
                log!("INFO:   Insert bone said it was okay to delete a joint");
            }
        }

        let flags = self.mem.u16(data);
        data += 2;
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            return false;
        }
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!  Check filesize to make sure we have room...  Offset of last frame data to find...
        // !!!BAD!!!
        // Go to the current base model
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let mut frame_data = self.mem.u32(frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let joint_data = self.rdy_read_ptr(data + 8, data_start);

        let num_vertex = self.mem.u16(base_model_data);
        base_model_data += 2;
        base_model_data += 2;
        let mut num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        base_model_data += 2;
        if joint_xyz != NULL {
            // Insert a joint...  Go through all frame data looking for matching base models to add joint position...
            for i in 0..num_bone_frame {
                frame_data = self.mem.u32(frame_data_start + i as u32 * BONE_FRAME_ENTRY_SIZE);
                let mut j = self.mem[frame_data + 2] as u16; // Base model for this frame...
                if j == base_model as u16 {
                    // Need to update this frame...  Insert coordinates...
                    frame_data += 11 + num_bone as u32 * 24;
                    frame_data += num_joint as u32 * 12;
                    if self.sdf_insert_data(frame_data, NULL, 12) {
                        // Put in the coordinate info...
                        self.mem.set_f32(frame_data, self.mem.f32(joint_xyz));
                        self.mem.set_f32(frame_data + 4, self.mem.f32(joint_xyz + 4));
                        self.mem.set_f32(frame_data + 8, self.mem.f32(joint_xyz + 8));

                        // Update frame data pointers...
                        j = i + 1;
                        while j < num_bone_frame {
                            self.mem.set_u32(
                                frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE,
                                self.mem.u32(frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE) + 12,
                            );
                            j += 1;
                        }
                    }
                }
            }

            // Insert joint info to base model..
            if self.sdf_insert_data(joint_data + ((num_joint as u32) << 2), NULL, 4) {
                // Added the joint to base model data...  Write size...
                self.mem.set_f32(joint_data + ((num_joint as u32) << 2), joint_size as f32 * JOINT_COLLISION_SCALE);

                // Update number of joints for this base model
                num_joint += 1;
                self.mem.set_u16(base_model_data - 4, num_joint);

                // Update all base model pointers at start of file
                data += 12;
                self.mem.set_u32(data, self.mem.u32(data) + 4);
                data += 4;
                base_model += 1;
                while base_model < num_base_model {
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += 4;
                    base_model += 1;
                }

                // Update bone frame pointers...
                for _i in 0..num_bone_frame {
                    self.mem.set_u32(data, self.mem.u32(data) + 4);
                    data += BONE_FRAME_ENTRY_SIZE;
                }
                log!("INFO:   Done with insert_joint");
                return true;
            }
            // If it got here, we probably screwed everything up...
            log!("ERROR:  Model corrupted by insert_joint()...  Shoulda fixed that...");
        } else {
            // Delete a given joint
            if joint_to_remove < num_joint {
                // Remove any attached bones to start with...  Should also renumber higher joints...
                if bone_delete_okay {
                    log!("INFO:   Deleting joint {}", joint_to_remove);
                    // Delete joint coordinates in every frame of animation
                    for i in 0..num_bone_frame {
                        frame_data = self.mem.u32(frame_data_start + i as u32 * BONE_FRAME_ENTRY_SIZE);
                        let mut j = self.mem[frame_data + 2] as u16; // Base model for this frame...
                        if j == base_model as u16 {
                            // Need to update this frame...  Insert coordinates...
                            frame_data += 11 + num_bone as u32 * 24;
                            frame_data += joint_to_remove as u32 * 12;
                            if self.sdf_insert_data(frame_data, NULL, -12) {
                                // Update frame data pointers...
                                j = i + 1;
                                while j < num_bone_frame {
                                    self.mem.set_u32(
                                        frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE,
                                        self.mem.u32(frame_data_start + j as u32 * BONE_FRAME_ENTRY_SIZE) - 12,
                                    );
                                    j += 1;
                                }
                            }
                        }
                    }

                    // Delete joint info from base model...
                    if self.sdf_insert_data(joint_data + ((joint_to_remove as u32) << 2), NULL, -4) {
                        // Update number of joints for this base model
                        num_joint -= 1;
                        self.mem.set_u16(base_model_data - 4, num_joint);

                        // Update all base model pointers at start of file
                        data += 12;
                        self.mem.set_u32(data, self.mem.u32(data) - 4);
                        data += 4;
                        base_model += 1;
                        while base_model < num_base_model {
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += 4;
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += 4;
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += 4;
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += 4;
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += 4;
                            base_model += 1;
                        }

                        // Update bone frame pointers...
                        for _i in 0..num_bone_frame {
                            self.mem.set_u32(data, self.mem.u32(data) - 4);
                            data += BONE_FRAME_ENTRY_SIZE;
                        }

                        // Must recalculate vertex attachments and scalars...
                        self.render_generate_bone_normals(start_data, frame);
                        for i in 0..num_vertex {
                            self.render_attach_vertex_to_bone(start_data, frame, i);
                            self.render_crunch_vertex(start_data, frame, i, true, 0);
                        }
                        log!("INFO:   Done with insert_joint");
                        return true;
                    }
                }
            }
        }
        log!("INFO:   Done with insert_joint");
        false
    }

    /// A better version of the function below...  Gets velocity of each joint from the
    /// its position in the previous frame...
    pub fn break_anim_joints(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        // Error check...
        if frame < 2 {
            return;
        }
        let last_frame = frame - 2;
        let next_frame = frame - 1;

        // Find our bone frames...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut last_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + last_frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut next_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + next_frame as u32 * BONE_FRAME_ENTRY_SIZE);

        // Find number of bones and joints for bone frame...
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let num_joint = self.mem.u16(data);
        data += 2;
        let num_bone = self.mem.u16(data);

        // Error check...
        if base_model != self.mem[last_frame_data + 2] {
            return;
        }
        if base_model != self.mem[next_frame_data + 2] {
            return;
        }

        // Skip to joint positions...
        frame_data += 11 + num_bone as u32 * 24;
        last_frame_data += 11 + num_bone as u32 * 24;
        next_frame_data += 11 + num_bone as u32 * 24;

        // Now handle each joint's movement offset...
        let mut position_xyz = frame_data;
        let mut last_position_xyz = last_frame_data;
        let mut next_position_xyz = next_frame_data;

        // Floor level...
        let z: f32 = 0.0;
        let mut velocity_xyz: [f32; 3] = [0.0; 3];
        for _i in 0..num_joint {
            velocity_xyz[X] = self.mem.f32(next_position_xyz) - self.mem.f32(last_position_xyz);
            velocity_xyz[Y] = self.mem.f32(next_position_xyz + 4) - self.mem.f32(last_position_xyz + 4);
            velocity_xyz[Z] = self.mem.f32(next_position_xyz + 8) - self.mem.f32(last_position_xyz + 8);
            velocity_xyz[Z] -= 0.03;
            self.mem.set_f32(position_xyz, self.mem.f32(position_xyz) + velocity_xyz[X]);
            self.mem.set_f32(position_xyz + 4, self.mem.f32(position_xyz + 4) + velocity_xyz[Y]);
            self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) + velocity_xyz[Z]);
            if self.mem.f32(position_xyz + 8) < z {
                self.mem.set_f32(position_xyz, self.mem.f32(position_xyz) - (velocity_xyz[X] * 0.25));
                self.mem.set_f32(position_xyz + 4, self.mem.f32(position_xyz + 4) - (velocity_xyz[Y] * 0.25));

                self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) - z);
                self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) * -0.5);
                self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) + z);
            }
            position_xyz += 12;
            last_position_xyz += 12;
            next_position_xyz += 12;
        }

        self.render_fix_model_to_bone_length(data_start, frame, 9999);
        self.render_generate_bone_normals(data_start, frame);
    }

    /// This function returns the number of bones in base model 0 of the given RDY file...
    pub fn get_number_of_bones(&mut self, mut data: Ptr) -> u16 {
        let data_start = data;
        data += 6;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to base model 0
        data = self.rdy_read_ptr(data, data_start) + 6;
        self.mem.u16(data)
    }
}
