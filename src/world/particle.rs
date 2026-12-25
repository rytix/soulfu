// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const ATTACHED_SCALAR_MAX: f32 = 4.0;
pub const ATTACHED_SCALAR_MULTIPLY: f32 = 16.0;
pub const ATTACHED_SCALAR_DIVIDE: f32 = 0.0625;
pub const ATTACHED_SCALAR_ADD: i32 = 64;

impl Game {
    /// This function attaches a particle to a given character, returning TRUE if it worked,
    /// or FALSE if it didn't...  World bone frame information must've been generated for character
    /// prior to calling...
    pub fn particle_attach_to_character(&mut self, particle: u16, character: u16, bone_type: u8) -> bool {
        let stack = self.mem.enter();
        let distance_xyz = self.mem.alloca(12); // [f32; 3]

        // Get information from the character variables...
        if self.object.main_character_on[character as usize] == 0 {
            self.mem.leave(stack);
            return false;
        }
        let ch = Character::nth(character as u32);
        let mut data = self.model_slot_get_ptr(ch.base_model().ptr());
        if data == NULL {
            self.mem.leave(stack);
            return false;
        }
        let rdy_start = data;
        let frame = self.mem.get(ch.frame());

        // Start reading the RDY file...
        data += 3;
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
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, rdy_start);
        let num_bone = self.mem.u16(base_model_data + 6);

        // Skip to the bone connection info of the base model...
        let mut bone_data = self.rdy_read_ptr(data + 16, rdy_start);

        // Go to the current frame...
        frame_data = self.character.temp_character_bone_frame[character as usize];
        let joint_data = frame_data + num_bone as u32 * 24;
        let mut direction_xyz: [f32; 3] = [0.0; 3];
        let mut joint: [u16; 2] = [0; 2];
        let mut midpoint_xyz: [f32; 3] = [0.0; 3];
        let mut scalars_xyz: [f32; 3] = [0.0; 3];

        // Make sure frame data is valid...
        if frame_data != NULL {
            // Get the particle information...
            let part = Particle::nth(particle as u32);
            if self.mem.get(part.flags()) & PART_SPIN_ON != 0 {
                // Single point particle
                midpoint_xyz[X] = self.mem.get(part.x());
                midpoint_xyz[Y] = self.mem.get(part.y());
                midpoint_xyz[Z] = self.mem.get(part.z());
            } else {
                // Double point particle
                midpoint_xyz[X] = (self.mem.get(part.x()) + self.mem.get(part.last_x())) * 0.5;
                midpoint_xyz[Y] = (self.mem.get(part.y()) + self.mem.get(part.last_y())) * 0.5;
                midpoint_xyz[Z] = (self.mem.get(part.z()) + self.mem.get(part.last_z())) * 0.5;
            }

            // Bone type 255 is special cased as a vertex-overlaping type...
            if bone_type == 255 {
                // Search for closest vertex in the model...
                let mut nearest_distance: f32 = 9999.9;
                let mut nearest_vertex_data: Ptr = NULL;

                // Go through each model segment...
                for j in 0..10u16 {
                    // Find out some stuff about our sub-model...
                    data = self.model_slot_get_ptr(ch.model(j as u32).ptr());
                    if data != NULL {
                        let rdy_start_j = data;
                        data += 3;
                        data += 3;
                        data += 256;
                        data += MAX_DDD_SHADOW_TEXTURE;

                        // Assume base model 0...
                        base_model_data = self.rdy_read_ptr(data, rdy_start_j);
                        let num_vertex = self.mem.u16(base_model_data);

                        // Skip to the bone connection info of the base model...
                        let mut vertex_data = base_model_data + 8;
                        bone_data = self.rdy_read_ptr(data + 16, rdy_start_j);

                        // Generate vertex coordinates for this sub-model, based on bone locations...
                        self.render_bone_frame(base_model_data, bone_data, frame_data);
                        for _i in 0..num_vertex {
                            self.mem.set_f32(distance_xyz, self.mem.f32(vertex_data) - midpoint_xyz[X]);
                            self.mem.set_f32(distance_xyz + 4, self.mem.f32(vertex_data + 4) - midpoint_xyz[Y]);
                            self.mem.set_f32(distance_xyz + 8, self.mem.f32(vertex_data + 8) - midpoint_xyz[Z]);
                            let distance = self.vector_length(distance_xyz);

                            // See if it's the best vertex or not...
                            if distance < nearest_distance {
                                // Remember it...
                                nearest_vertex_data = vertex_data;
                                nearest_distance = distance;
                            }
                            vertex_data += 64;
                        }
                    }
                }

                // 0  - X
                // 4  - Y
                // 8  - Z
                // 12 - bind A
                // 13 - bind B
                // 14 - weight
                // 15 - normal X
                // 19 - normal Y
                // 23 - normal Z
                // 27 - height percent A
                // 31 - height percent B
                // 35 - forward offset A
                // 39 - forward offset B
                // 43 - side offset A
                // 47 - side offset B
                // Did we find a valid vertex?
                if nearest_vertex_data != NULL {
                    // Fill in the particle information...
                    let mut binding = self.mem[nearest_vertex_data + 14] >> 6 & 1;
                    self.mem[part.bone()] = self.mem[nearest_vertex_data + (12 + binding as u32)];

                    // Front end (xyz) of particle...
                    binding <<= 2;
                    scalars_xyz[X] = self.mem.f32(nearest_vertex_data + 27 + binding as u32); // Height
                    scalars_xyz[Y] = self.mem.f32(nearest_vertex_data + 35 + binding as u32); // Forward
                    scalars_xyz[Z] = self.mem.f32(nearest_vertex_data + 43 + binding as u32); // Side
                    if scalars_xyz[X] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[X] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[X] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[X] = -ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Y] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[Y] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Y] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[Y] = -ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Z] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[Z] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Z] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[Z] = -ATTACHED_SCALAR_MAX;
                    }
                    self.mem[part.place_on_bone(0)] =
                        (scalars_xyz[X] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                    self.mem[part.place_on_bone(1)] =
                        (scalars_xyz[Y] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                    self.mem[part.place_on_bone(2)] =
                        (scalars_xyz[Z] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;

                    // Back end (last_xyz) of particle...
                    scalars_xyz[X] *= 1.0 + self.mem.get(part.length());
                    scalars_xyz[Y] *= 1.0 + self.mem.get(part.length());
                    scalars_xyz[Z] *= 1.0 + self.mem.get(part.length());
                    if scalars_xyz[X] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[X] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[X] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[X] = -ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Y] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[Y] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Y] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[Y] = -ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Z] > ATTACHED_SCALAR_MAX {
                        scalars_xyz[Z] = ATTACHED_SCALAR_MAX;
                    }
                    if scalars_xyz[Z] < -ATTACHED_SCALAR_MAX {
                        scalars_xyz[Z] = -ATTACHED_SCALAR_MAX;
                    }
                    self.mem[part.place_on_bone(3)] =
                        (scalars_xyz[X] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                    self.mem[part.place_on_bone(4)] =
                        (scalars_xyz[Y] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                    self.mem[part.place_on_bone(5)] =
                        (scalars_xyz[Z] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;

                    // Set the particle to be attached to the bone we found...
                    self.mem.set(part.flags(), self.mem.get(part.flags()) | PART_STUCK_ON);
                    self.mem.set(part.stuck_to(), character);
                    self.mem.leave(stack);
                    return true;
                }
            } else {
                // Search for the nearest bone...
                let mut nearest_bone: u16 = 0;
                let mut nearest_distance: f32 = 9999.9;
                for i in 0..num_bone {
                    // Only attach to normal bones, not weapon grips and other types...  Or attach only to weapons...
                    if self.mem[bone_data] == bone_type {
                        joint[0] = self.mem.u16(bone_data + 1);
                        joint[1] = self.mem.u16(bone_data + 3);
                        joint[0] *= 3;
                        joint[1] *= 3;

                        // Find the bone's midpoint...
                        self.mem.set_f32(
                            distance_xyz,
                            (self.mem.f32(joint_data + joint[0] as u32 * 4)
                                + self.mem.f32(joint_data + joint[1] as u32 * 4))
                                * 0.5,
                        );
                        self.mem.set_f32(
                            distance_xyz + 4,
                            (self.mem.f32(joint_data + joint[0] as u32 * 4 + 4)
                                + self.mem.f32(joint_data + joint[1] as u32 * 4 + 4))
                                * 0.5,
                        );
                        self.mem.set_f32(
                            distance_xyz + 8,
                            (self.mem.f32(joint_data + joint[0] as u32 * 4 + 8)
                                + self.mem.f32(joint_data + joint[1] as u32 * 4 + 8))
                                * 0.5,
                        );

                        // Find the distance from midpoint to midpoint...
                        self.mem.set_f32(distance_xyz, self.mem.f32(distance_xyz) - midpoint_xyz[X]);
                        self.mem.set_f32(distance_xyz + 4, self.mem.f32(distance_xyz + 4) - midpoint_xyz[Y]);
                        self.mem.set_f32(distance_xyz + 8, self.mem.f32(distance_xyz + 8) - midpoint_xyz[Z]);
                        let distance = self.vector_length(distance_xyz);

                        // See if it's the best bone or not...
                        if distance < nearest_distance {
                            nearest_bone = i;
                            nearest_distance = distance;
                        }
                    }
                    bone_data += 9;
                }

                // Set the particle to be attached to the bone we found...
                self.mem.set(part.flags(), self.mem.get(part.flags()) | PART_STUCK_ON);
                self.mem[part.bone()] = nearest_bone as u8;
                self.mem.set(part.stuck_to(), character);

                // Figger' the normal scalars for generating the particle position...
                bone_data = self.rdy_read_ptr(data + 16, rdy_start);
                bone_data += nearest_bone as u32 * 9;
                joint[0] = self.mem.u16(bone_data + 1);
                joint[1] = self.mem.u16(bone_data + 3);
                joint[0] *= 3;
                joint[1] *= 3;
                frame_data += nearest_bone as u32 * 24;
                direction_xyz[X] =
                    self.mem.f32(joint_data + joint[1] as u32 * 4) - self.mem.f32(joint_data + joint[0] as u32 * 4);
                direction_xyz[Y] = self.mem.f32(joint_data + joint[1] as u32 * 4 + 4)
                    - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4);
                direction_xyz[Z] = self.mem.f32(joint_data + joint[1] as u32 * 4 + 8)
                    - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8);
                self.mem.set_f32(distance_xyz, self.mem.get(part.x()) - self.mem.f32(joint_data + joint[0] as u32 * 4));
                self.mem.set_f32(
                    distance_xyz + 4,
                    self.mem.get(part.y()) - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4),
                );
                self.mem.set_f32(
                    distance_xyz + 8,
                    self.mem.get(part.z()) - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8),
                );
                let mut length = self.mem.f32(bone_data + 5);
                if length < 0.00001 {
                    length = 0.00001;
                }
                length = length * length;
                scalars_xyz[X] = (direction_xyz[X] * self.mem.f32(distance_xyz)
                    + direction_xyz[Y] * self.mem.f32(distance_xyz + 4)
                    + direction_xyz[Z] * self.mem.f32(distance_xyz + 8))
                    / length; // Height
                scalars_xyz[Y] = self.mem.f32(frame_data) * self.mem.f32(distance_xyz)
                    + self.mem.f32(frame_data + 4) * self.mem.f32(distance_xyz + 4)
                    + self.mem.f32(frame_data + 8) * self.mem.f32(distance_xyz + 8); // Forward
                scalars_xyz[Z] = self.mem.f32(frame_data + 12) * self.mem.f32(distance_xyz)
                    + self.mem.f32(frame_data + 12 + 4) * self.mem.f32(distance_xyz + 4)
                    + self.mem.f32(frame_data + 12 + 8) * self.mem.f32(distance_xyz + 8); // Side
                if scalars_xyz[X] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[X] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[X] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[X] = -ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Y] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[Y] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Y] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[Y] = -ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Z] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[Z] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Z] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[Z] = -ATTACHED_SCALAR_MAX;
                }
                self.mem[part.place_on_bone(0)] =
                    (scalars_xyz[X] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                self.mem[part.place_on_bone(1)] =
                    (scalars_xyz[Y] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                self.mem[part.place_on_bone(2)] =
                    (scalars_xyz[Z] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;

                // Figger' the normal scalars for generating the particle's last position...
                direction_xyz[X] =
                    self.mem.f32(joint_data + joint[1] as u32 * 4) - self.mem.f32(joint_data + joint[0] as u32 * 4);
                direction_xyz[Y] = self.mem.f32(joint_data + joint[1] as u32 * 4 + 4)
                    - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4);
                direction_xyz[Z] = self.mem.f32(joint_data + joint[1] as u32 * 4 + 8)
                    - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8);
                self.mem.set_f32(
                    distance_xyz,
                    self.mem.get(part.last_x()) - self.mem.f32(joint_data + joint[0] as u32 * 4),
                );
                self.mem.set_f32(
                    distance_xyz + 4,
                    self.mem.get(part.last_y()) - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4),
                );
                self.mem.set_f32(
                    distance_xyz + 8,
                    self.mem.get(part.last_z()) - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8),
                );
                scalars_xyz[X] = (direction_xyz[X] * self.mem.f32(distance_xyz)
                    + direction_xyz[Y] * self.mem.f32(distance_xyz + 4)
                    + direction_xyz[Z] * self.mem.f32(distance_xyz + 8))
                    / length; // Height
                scalars_xyz[Y] = self.mem.f32(frame_data) * self.mem.f32(distance_xyz)
                    + self.mem.f32(frame_data + 4) * self.mem.f32(distance_xyz + 4)
                    + self.mem.f32(frame_data + 8) * self.mem.f32(distance_xyz + 8); // Forward
                scalars_xyz[Z] = self.mem.f32(frame_data + 12) * self.mem.f32(distance_xyz)
                    + self.mem.f32(frame_data + 12 + 4) * self.mem.f32(distance_xyz + 4)
                    + self.mem.f32(frame_data + 12 + 8) * self.mem.f32(distance_xyz + 8); // Side
                if scalars_xyz[X] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[X] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[X] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[X] = -ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Y] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[Y] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Y] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[Y] = -ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Z] > ATTACHED_SCALAR_MAX {
                    scalars_xyz[Z] = ATTACHED_SCALAR_MAX;
                }
                if scalars_xyz[Z] < -ATTACHED_SCALAR_MAX {
                    scalars_xyz[Z] = -ATTACHED_SCALAR_MAX;
                }
                self.mem[part.place_on_bone(3)] =
                    (scalars_xyz[X] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                self.mem[part.place_on_bone(4)] =
                    (scalars_xyz[Y] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                self.mem[part.place_on_bone(5)] =
                    (scalars_xyz[Z] * ATTACHED_SCALAR_MULTIPLY + ATTACHED_SCALAR_ADD as f32) as i32 as u8;
                self.mem.leave(stack);
                return true;
            }
        }
        self.mem.leave(stack);
        false
    }

    /// This function draws a particle.  Culling should be off.  Blend mode should be
    /// set prior to call.
    pub fn particle_draw(&mut self, part: Particle) {
        if self.thrown_draw(part) {
            return;
        }
        let stack = self.mem.enter();
        let last_xyz = self.mem.alloca(12); // [f32; 3]
        let line_xyz = self.mem.alloca(12); // [f32; 3]
        let offset_xyz = self.mem.alloca(12); // [f32; 3]
        let up_xyz = self.mem.alloca(12); // [f32; 3]
        let color = self.mem.alloca(4); // [u8; 4]
        self.mem.set_f32(up_xyz, 0.0);
        self.mem.set_f32(up_xyz + 4, 0.0);
        self.mem.set_f32(up_xyz + 8, 1.0);

        // Figure out the texture...
        let mut texture = self.model_slot_get_ptr(part.image().ptr());
        if texture == NULL {
            self.mem.leave(stack);
            return;
        }
        texture += 2;
        display_pick_texture(self.mem.u32(texture));

        // Get the particle color...
        self.mem[color] = self.mem[part.red()];
        self.mem[color + 1] = self.mem[part.green()];
        self.mem[color + 2] = self.mem[part.blue()];
        // Modify lighting for falling in pits...
        if self.mem.get(part.z()) < ROOM_PIT_HIGH_LEVEL {
            if self.mem.get(part.z()) < ROOM_PIT_LOW_LEVEL {
                self.mem[color] = 0;
                self.mem[color + 1] = 0;
                self.mem[color + 2] = 0;
            } else {
                let number = 255 - (16.0 * (ROOM_PIT_HIGH_LEVEL - self.mem.get(part.z()))) as i32 as u8;
                self.mem[color] = ((self.mem[color] as i32 * number as i32) >> 8) as u8;
                self.mem[color + 1] = ((self.mem[color + 1] as i32 * number as i32) >> 8) as u8;
                self.mem[color + 2] = ((self.mem[color + 2] as i32 * number as i32) >> 8) as u8;
            }
        }
        self.mem[color + 3] = self.mem[part.alpha()];
        self.display_color_alpha(color);

        // Two different styles of rendering...  Line like between current and last points...
        // Or single point with a spinny amount...
        let flags = self.mem.get(part.flags());
        let mut height: f32;
        if flags & PART_SPIN_ON != 0 {
            // One point rendering...
            // Can be either normal spinny particle (aligned against camera) or a flat spinny
            // particle (flat on xy plane)
            if flags & PART_FLAT_ON != 0 {
                // Calculate the positions of the corners of the flat particle...
                let bad_rotation = self.mem.get(part.spin()) as f32 * 2.0 * PI / 65536.0;
                let cosine = cos(bad_rotation) * 0.5;
                let sine = sin(bad_rotation) * 0.5;

                // Rotate according to spinny amount...
                self.mem.set_f32(line_xyz, sine);
                self.mem.set_f32(line_xyz + 4, cosine);
                self.mem.set_f32(offset_xyz, cosine);
                self.mem.set_f32(offset_xyz + 4, -sine);

                // Scale by length & width...
                self.mem.set_f32(line_xyz, self.mem.f32(line_xyz) * self.mem.get(part.length()));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(line_xyz + 4) * self.mem.get(part.length()));
                self.mem.set_f32(offset_xyz, self.mem.f32(offset_xyz) * self.mem.get(part.width()));
                self.mem.set_f32(offset_xyz + 4, self.mem.f32(offset_xyz + 4) * self.mem.get(part.width()));

                // Render the particle...
                self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()));
                display_start_fan();
                self.mem.set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz) - self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(TEXPOS_CORNER_XY);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(TEXPOS_CORNER_XY + 8);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(TEXPOS_CORNER_XY + 16);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) - self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(TEXPOS_CORNER_XY + 24);
                self.display_vertex(last_xyz);
                display_end();
            } else {
                self.mem.set_f32(last_xyz, self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * 0.5);
                self.mem.set_f32(last_xyz + 4, self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * 0.5);
                self.mem.set_f32(last_xyz + 8, self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * 0.5);

                self.mem.set_f32(offset_xyz, self.mem.f32(ROTATE_CAMERA_MATRIX) * 0.5);
                self.mem.set_f32(offset_xyz + 4, self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * 0.5);
                self.mem.set_f32(offset_xyz + 8, self.mem.f32(ROTATE_CAMERA_MATRIX + 32) * 0.5);

                // !!!BAD!!!
                // !!!BAD!!!  Need to redo for precomputed sin/cos
                // !!!BAD!!!
                let bad_rotation = self.mem.get(part.spin()) as f32 * 2.0 * PI / 65536.0;
                let cosine = cos(bad_rotation);
                let mut sine = sin(bad_rotation);

                // Rotate according to spinny amount...
                self.mem.set_f32(line_xyz, sine * self.mem.f32(offset_xyz) + cosine * self.mem.f32(last_xyz));
                self.mem
                    .set_f32(line_xyz + 4, sine * self.mem.f32(offset_xyz + 4) + cosine * self.mem.f32(last_xyz + 4));
                self.mem
                    .set_f32(line_xyz + 8, sine * self.mem.f32(offset_xyz + 8) + cosine * self.mem.f32(last_xyz + 8));
                sine = -sine;
                self.mem.set_f32(offset_xyz, sine * self.mem.f32(last_xyz) + cosine * self.mem.f32(offset_xyz));
                self.mem
                    .set_f32(offset_xyz + 4, sine * self.mem.f32(last_xyz + 4) + cosine * self.mem.f32(offset_xyz + 4));
                self.mem
                    .set_f32(offset_xyz + 8, sine * self.mem.f32(last_xyz + 8) + cosine * self.mem.f32(offset_xyz + 8));

                // Scale by length and width...
                self.mem.set_f32(line_xyz, self.mem.f32(line_xyz) * self.mem.get(part.length()));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(line_xyz + 4) * self.mem.get(part.length()));
                self.mem.set_f32(line_xyz + 8, self.mem.f32(line_xyz + 8) * self.mem.get(part.length()));
                self.mem.set_f32(offset_xyz, self.mem.f32(offset_xyz) * self.mem.get(part.width()));
                self.mem.set_f32(offset_xyz + 4, self.mem.f32(offset_xyz + 4) * self.mem.get(part.width()));
                self.mem.set_f32(offset_xyz + 8, self.mem.f32(offset_xyz + 8) * self.mem.get(part.width()));

                if self.mem.get(part.flags()) & PART_NUMBER_ON != 0 {
                    // Particle is a number particle...
                    let mut number = self.mem[part.number_shown()];
                    if number < 10 {
                        // Single digit number...  Generate texture coordinates...  Y already filled in...
                        self.mem.set_f32(TEXPOS_NUMBER_XY, number as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 8, (number as i32 + 1) as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 16, self.mem.f32(TEXPOS_NUMBER_XY + 8));
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 24, self.mem.f32(TEXPOS_NUMBER_XY));

                        // Render the particle...
                        display_start_fan();
                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) + self.mem.f32(line_xyz) - self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) + self.mem.f32(line_xyz) + self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 8);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) - self.mem.f32(line_xyz) + self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 16);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) - self.mem.f32(line_xyz) - self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 24);
                        self.display_vertex(last_xyz);
                        display_end();
                    } else {
                        // Double digit number (limit to 99)
                        if number > 99 {
                            number = 99;
                        }
                        self.mem.set_f32(offset_xyz, self.mem.f32(offset_xyz) + self.mem.f32(offset_xyz));
                        self.mem.set_f32(offset_xyz + 4, self.mem.f32(offset_xyz + 4) + self.mem.f32(offset_xyz + 4));
                        self.mem.set_f32(offset_xyz + 8, self.mem.f32(offset_xyz + 8) + self.mem.f32(offset_xyz + 8));

                        // Draw the high digit first...
                        let mut digit = number / 10;
                        self.mem.set_f32(TEXPOS_NUMBER_XY, digit as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 8, (digit as i32 + 1) as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 16, self.mem.f32(TEXPOS_NUMBER_XY + 8));
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 24, self.mem.f32(TEXPOS_NUMBER_XY));
                        display_start_fan();
                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) + self.mem.f32(line_xyz) - self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz));
                        self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) + self.mem.f32(line_xyz + 4));
                        self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) + self.mem.f32(line_xyz + 8));
                        self.display_texpos(TEXPOS_NUMBER_XY + 8);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz));
                        self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) - self.mem.f32(line_xyz + 4));
                        self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) - self.mem.f32(line_xyz + 8));
                        self.display_texpos(TEXPOS_NUMBER_XY + 16);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) - self.mem.f32(line_xyz) - self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 24);
                        self.display_vertex(last_xyz);
                        display_end();

                        // Draw the low digit second...
                        digit = number % 10;
                        self.mem.set_f32(TEXPOS_NUMBER_XY, digit as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 8, (digit as i32 + 1) as f32 * 0.0625);
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 16, self.mem.f32(TEXPOS_NUMBER_XY + 8));
                        self.mem.set_f32(TEXPOS_NUMBER_XY + 24, self.mem.f32(TEXPOS_NUMBER_XY));
                        display_start_fan();
                        self.mem.set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz));
                        self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) + self.mem.f32(line_xyz + 4));
                        self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) + self.mem.f32(line_xyz + 8));
                        self.display_texpos(TEXPOS_NUMBER_XY);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) + self.mem.f32(line_xyz) + self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 8);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(
                            last_xyz,
                            self.mem.get(part.x()) - self.mem.f32(line_xyz) + self.mem.f32(offset_xyz),
                        );
                        self.mem.set_f32(
                            last_xyz + 4,
                            self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                        );
                        self.mem.set_f32(
                            last_xyz + 8,
                            self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                        );
                        self.display_texpos(TEXPOS_NUMBER_XY + 16);
                        self.display_vertex(last_xyz);

                        self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz));
                        self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) - self.mem.f32(line_xyz + 4));
                        self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) - self.mem.f32(line_xyz + 8));
                        self.display_texpos(TEXPOS_NUMBER_XY + 24);
                        self.display_vertex(last_xyz);
                        display_end();
                    }
                } else {
                    // Render the particle...
                    display_start_fan();
                    self.mem
                        .set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz) - self.mem.f32(offset_xyz));
                    self.mem.set_f32(
                        last_xyz + 4,
                        self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                    );
                    self.mem.set_f32(
                        last_xyz + 8,
                        self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                    );
                    self.display_texpos(TEXPOS_CORNER_XY);
                    self.display_vertex(last_xyz);

                    self.mem
                        .set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                    self.mem.set_f32(
                        last_xyz + 4,
                        self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                    );
                    self.mem.set_f32(
                        last_xyz + 8,
                        self.mem.get(part.z()) + self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                    );
                    self.display_texpos(TEXPOS_CORNER_XY + 8);
                    self.display_vertex(last_xyz);

                    self.mem
                        .set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                    self.mem.set_f32(
                        last_xyz + 4,
                        self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                    );
                    self.mem.set_f32(
                        last_xyz + 8,
                        self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) + self.mem.f32(offset_xyz + 8),
                    );
                    self.display_texpos(TEXPOS_CORNER_XY + 16);
                    self.display_vertex(last_xyz);

                    self.mem
                        .set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) - self.mem.f32(offset_xyz));
                    self.mem.set_f32(
                        last_xyz + 4,
                        self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                    );
                    self.mem.set_f32(
                        last_xyz + 8,
                        self.mem.get(part.z()) - self.mem.f32(line_xyz + 8) - self.mem.f32(offset_xyz + 8),
                    );
                    self.display_texpos(TEXPOS_CORNER_XY + 24);
                    self.display_vertex(last_xyz);
                    display_end();
                }
            }
        } else {
            // Two point rendering...
            self.mem.set_f32(last_xyz, self.mem.get(part.last_x()));
            self.mem.set_f32(last_xyz + 4, self.mem.get(part.last_y()));
            self.mem.set_f32(last_xyz + 8, self.mem.get(part.last_z()));

            self.mem.set_f32(line_xyz, self.mem.get(part.x()) - self.mem.f32(last_xyz));
            self.mem.set_f32(line_xyz + 4, self.mem.get(part.y()) - self.mem.f32(last_xyz + 4));
            self.mem.set_f32(line_xyz + 8, self.mem.get(part.z()) - self.mem.f32(last_xyz + 8));

            // Change last xyz if fit to length flag is set...
            if flags & PART_FIT_LENGTH_ON != 0 {
                height = self.vector_length(line_xyz);
                // Scale by length...
                if height > 0.00001 {
                    height /= self.mem.get(part.length());
                    self.mem.set_f32(line_xyz, self.mem.f32(line_xyz) / height);
                    self.mem.set_f32(line_xyz + 4, self.mem.f32(line_xyz + 4) / height);
                    self.mem.set_f32(line_xyz + 8, self.mem.f32(line_xyz + 8) / height);
                    self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz));
                    self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) - self.mem.f32(line_xyz + 4));
                    self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) - self.mem.f32(line_xyz + 8));
                }
            } else {
                height = self.mem.get(part.length());
                if height > 1.001 {
                    self.mem.set_f32(line_xyz, self.mem.f32(line_xyz) * height);
                    self.mem.set_f32(line_xyz + 4, self.mem.f32(line_xyz + 4) * height);
                    self.mem.set_f32(line_xyz + 8, self.mem.f32(line_xyz + 8) * height);
                    self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz));
                    self.mem.set_f32(last_xyz + 4, self.mem.get(part.y()) - self.mem.f32(line_xyz + 4));
                    self.mem.set_f32(last_xyz + 8, self.mem.get(part.z()) - self.mem.f32(line_xyz + 8));
                }
            }

            if flags & PART_FLAT_ON != 0 {
                self.cross_product(line_xyz, up_xyz, offset_xyz);
            } else {
                self.cross_product(line_xyz, CAMERA_FORE_XYZ, offset_xyz);
            }
            height = self.vector_length(offset_xyz);
            if height > 0.00001 {
                height *= 2.0;
                // Scale by width...
                height /= self.mem.get(part.width());
                self.mem.set_f32(offset_xyz, self.mem.f32(offset_xyz) / height);
                self.mem.set_f32(offset_xyz + 4, self.mem.f32(offset_xyz + 4) / height);
                self.mem.set_f32(offset_xyz + 8, self.mem.f32(offset_xyz + 8) / height);

                display_start_fan();
                self.mem.set_f32(line_xyz, self.mem.get(part.x()) - self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.get(part.y()) - self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.get(part.z()) - self.mem.f32(offset_xyz + 8));
                self.display_texpos(TEXPOS_CORNER_XY);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.get(part.x()) + self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.get(part.y()) + self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.get(part.z()) + self.mem.f32(offset_xyz + 8));
                self.display_texpos(TEXPOS_CORNER_XY + 8);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.f32(last_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(last_xyz + 4) + self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.f32(last_xyz + 8) + self.mem.f32(offset_xyz + 8));
                self.display_texpos(TEXPOS_CORNER_XY + 16);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.f32(last_xyz) - self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(last_xyz + 4) - self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.f32(last_xyz + 8) - self.mem.f32(offset_xyz + 8));
                self.display_texpos(TEXPOS_CORNER_XY + 24);
                self.display_vertex(line_xyz);
                display_end();
            }
        }
        self.mem.leave(stack);
    }

    /// This function draws all of the particles in the room that are below the water level...
    pub fn particle_draw_below_water(&mut self) {
        // Change some display settings...
        display_cull_off();
        display_zbuffer_write_off();

        // Draw all of the transparent alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON == 0
                && self.mem.get(part.z()) <= self.room.room_water_level
                && self.mem.get(part.flags()) & PART_AFTER_WATER == 0
                && self.mem[part.alpha()] < 255
            {
                self.particle_draw(part);
            }
        }

        // Draw all of the solid alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON == 0
                && self.mem.get(part.z()) <= self.room.room_water_level
                && self.mem.get(part.flags()) & PART_AFTER_WATER == 0
                && self.mem[part.alpha()] > 254
            {
                self.particle_draw(part);
            }
        }

        // Draw all of the light particles...
        display_blend_light();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON != 0
                && self.mem.get(part.z()) <= self.room.room_water_level
                && self.mem.get(part.flags()) & PART_AFTER_WATER == 0
            {
                self.particle_draw(part);
            }
        }

        // Reset the video stuff to what it was...
        display_zbuffer_write_on();
        display_cull_on();
    }

    /// This function draws all of the particles in the room that are above the water level...
    pub fn particle_draw_above_water(&mut self) {
        // Change some display settings...
        display_cull_off();
        display_zbuffer_write_off();

        // Draw all of the transparent alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON == 0
                && (self.mem.get(part.z()) > self.room.room_water_level
                    || self.mem.get(part.flags()) & PART_AFTER_WATER != 0)
                && self.mem[part.alpha()] < 255
            {
                self.particle_draw(part);
            }
        }

        // Draw all of the solid alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON == 0
                && (self.mem.get(part.z()) > self.room.room_water_level
                    || self.mem.get(part.flags()) & PART_AFTER_WATER != 0)
                && self.mem[part.alpha()] > 254
            {
                self.particle_draw(part);
            }
        }

        // Draw all of the light particles...
        display_blend_light();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_LIGHT_ON != 0
                && (self.mem.get(part.z()) > self.room.room_water_level
                    || self.mem.get(part.flags()) & PART_AFTER_WATER != 0)
            {
                self.particle_draw(part);
            }
        }

        // Reset the video stuff to what it was...
        display_zbuffer_write_on();
        display_cull_on();
    }

    /// This function moves the particles in the room, calls their refreshes, updates
    /// timers, etc.
    pub fn particle_update_all(&mut self) {
        self.thrown_update();
        // Update all of the particles...
        let mut fast_count: u16 = 0;
        let mut joint: [u16; 2] = [0; 2];
        let mut scalar_xyz: [f32; 3] = [0.0; 3];
        let mut i: u16 = 0;
        while i < MAX_PARTICLE {
            if self.object.main_particle_on[i as usize] != 0 {
                let part = Particle::nth(i as u32);
                let flags = self.mem.get(part.flags());

                // Spin
                self.mem.set(part.spin(), self.mem.get(part.spin()) + self.mem.get(part.spin_velocity()));

                // Update position for stuck particles...
                if flags & PART_STUCK_ON != 0 {
                    // Figger out who we're stuck to...
                    let mut bone = self.mem[part.bone()] as u16;
                    let character = self.mem.get(part.stuck_to()) & (MAX_CHARACTER - 1);
                    let ch = Character::nth(character as u32);
                    let mut data = self.model_slot_get_ptr(ch.base_model().ptr());
                    if self.object.main_character_on[character as usize] != 0 && data != NULL {
                        let rdy_start2 = data;
                        let mut frame = self.mem.get(ch.frame());

                        // Start reading the RDY file...
                        data += 3;
                        let num_base_model = self.mem[data] as u16;
                        data += 1;
                        let num_bone_frame = self.mem.u16(data);
                        data += 2;
                        if frame >= num_bone_frame {
                            frame = 0;
                        }
                        data += 256;
                        data += MAX_DDD_SHADOW_TEXTURE;

                        // Go to the current base model
                        let mut frame_data = self.mem.u32(
                            data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE,
                        );
                        let base_model = self.mem[frame_data + 2];
                        data += base_model as u32 * 20;
                        let mut base_model_data = self.rdy_read_ptr(data, rdy_start2);
                        base_model_data += 6;
                        let num_bone = self.mem.u16(base_model_data);
                        if bone >= num_bone {
                            bone = 0;
                        }

                        // Skip to the bone connection info of the base model...
                        base_model_data = self.rdy_read_ptr(data + 16, rdy_start2);
                        base_model_data += bone as u32 * 9;
                        joint[0] = self.mem.u16(base_model_data + 1);
                        joint[1] = self.mem.u16(base_model_data + 3);
                        joint[0] *= 3;
                        joint[1] *= 3;

                        // Go to the current frame...
                        frame_data = self.character.temp_character_bone_frame[character as usize];
                        if frame_data != NULL {
                            let joint_data = frame_data + num_bone as u32 * 24;
                            frame_data += 24 * bone as u32;

                            // Find the particle position...  Not too complicated...
                            scalar_xyz[X] = (self.mem[part.place_on_bone(0)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            scalar_xyz[Y] = (self.mem[part.place_on_bone(1)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            scalar_xyz[Z] = (self.mem[part.place_on_bone(2)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            self.mem.set(
                                part.x(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 12) * scalar_xyz[Z],
                            );
                            self.mem.set(
                                part.y(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4 + 4)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4 + 4)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data + 4) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 16) * scalar_xyz[Z],
                            );
                            self.mem.set(
                                part.z(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4 + 8)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4 + 8)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data + 8) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 20) * scalar_xyz[Z],
                            );

                            // Find the last particle position...  Not too complicated...
                            scalar_xyz[X] = (self.mem[part.place_on_bone(3)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            scalar_xyz[Y] = (self.mem[part.place_on_bone(4)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            scalar_xyz[Z] = (self.mem[part.place_on_bone(5)] as i16 as i32 - ATTACHED_SCALAR_ADD)
                                as f32
                                * ATTACHED_SCALAR_DIVIDE;
                            self.mem.set(
                                part.last_x(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 12) * scalar_xyz[Z],
                            );
                            self.mem.set(
                                part.last_y(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4 + 4)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4 + 4)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4 + 4))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data + 4) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 16) * scalar_xyz[Z],
                            );
                            self.mem.set(
                                part.last_z(),
                                self.mem.f32(joint_data + joint[0] as u32 * 4 + 8)
                                    + (self.mem.f32(joint_data + joint[1] as u32 * 4 + 8)
                                        - self.mem.f32(joint_data + joint[0] as u32 * 4 + 8))
                                        * scalar_xyz[X]
                                    + self.mem.f32(frame_data + 8) * scalar_xyz[Y]
                                    + self.mem.f32(frame_data + 20) * scalar_xyz[Z],
                            );
                        }
                    } else {
                        // Poof particle...  Either character it was attached to poof'd, or that character's model has become invalid...
                        // Should automatically get poofed when obj_destroy() is called for character, so this is a double check...
                        self.obj_destroy(part.ptr());
                    }
                } else {
                    // Update motion...
                    // Do water collisions...
                    if self.mem.get(part.z()) < self.room.room_water_level && flags & PART_WALL_COLLISION_ON != 0 {
                        // Particle is now in water...
                        if flags & PART_IN_WATER == 0 {
                            // But wasn it in water last frame?
                            self.mem[part.event()] = if self.mem[part.just_spawned()] as i32 == 1 {
                                EVENT_SPAWNED_IN_WATER
                            } else {
                                EVENT_HIT_WATER
                            };
                            self.fast_run_script(
                                self.object.main_particle_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                part.ptr(),
                            );
                            self.mem.set(part.flags(), self.mem.get(part.flags()) | PART_IN_WATER);
                        }
                    } else {
                        // Particle is not in water...
                        self.mem.set(part.flags(), self.mem.get(part.flags()) & (65535 - PART_IN_WATER));
                    }
                    // Clear the Just Spawn'd flag...
                    self.mem[part.just_spawned()] = 0;

                    // Remember last_xyz...
                    if self.mem[part.trail()] != 0 {
                        // Trail is set, so the last_xyz gets sluggified...
                        let distance = self.mem[part.trail()] as f32 / 255.0;
                        let collide_distance = 1.0 - distance;
                        self.mem.set(
                            part.last_x(),
                            distance * self.mem.get(part.last_x()) + collide_distance * self.mem.get(part.x()),
                        );
                        self.mem.set(
                            part.last_y(),
                            distance * self.mem.get(part.last_y()) + collide_distance * self.mem.get(part.y()),
                        );
                        self.mem.set(
                            part.last_z(),
                            distance * self.mem.get(part.last_z()) + collide_distance * self.mem.get(part.z()),
                        );
                    } else {
                        // Last_xyz is the actual last position (normal way it works)
                        self.mem.set(part.last_x(), self.mem.get(part.x()));
                        self.mem.set(part.last_y(), self.mem.get(part.y()));
                        self.mem.set(part.last_z(), self.mem.get(part.z()));
                    }

                    // Gravity
                    if flags & PART_GRAVITY_ON != 0 {
                        self.mem.set(part.velocity_z(), self.mem.get(part.velocity_z()) + GRAVITY);

                        if flags & PART_IN_WATER != 0 {
                            // Solid objects (affected by gravity and wall collisions) should be slowed by water friction...
                            self.mem.set(part.velocity_x(), self.mem.get(part.velocity_x()) * 0.90);
                            self.mem.set(part.velocity_y(), self.mem.get(part.velocity_y()) * 0.90);
                            self.mem.set(part.velocity_z(), self.mem.get(part.velocity_z()) * 0.75);
                        }
                    }

                    // Motion...
                    self.mem.set(part.x(), self.mem.get(part.x()) + self.mem.get(part.velocity_x()));
                    self.mem.set(part.y(), self.mem.get(part.y()) + self.mem.get(part.velocity_y()));
                    self.mem.set(part.z(), self.mem.get(part.z()) + self.mem.get(part.velocity_z()));
                }

                // Do wall/floor collisions...
                if flags & PART_WALL_COLLISION_ON != 0 {
                    let mut x = self.mem.get(part.x());
                    let y = self.mem.get(part.y());
                    let z = self.room_heightmap_height(self.common.roombuffer, x, y);
                    if z > self.mem.get(part.z()) - self.mem.get(part.collision_size()) {
                        // Bottom of particle (gotten using colsize) is below the floor...
                        x = self.mem.get(part.velocity_z()); // vz...
                        x = x.abs();
                        if z > self.mem.get(part.z()) + x {
                            // Top of particle (gotten using vz) is also below the floor...
                            // That sounds like a wall to me...
                            self.mem[part.event()] = EVENT_HIT_WALL;
                            self.fast_run_script(
                                self.object.main_particle_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                part.ptr(),
                            );
                        } else {
                            // Looks like a floor...
                            self.mem[part.event()] = EVENT_HIT_FLOOR;
                            self.fast_run_script(
                                self.object.main_particle_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                part.ptr(),
                            );
                        }
                    }
                }

                // Do particle-door collisions...
                if (flags & PART_CHAR_COLLISION_ON != 0
                    && (flags & PART_SLOW_ON == 0 || self.engine.main_game_frame & 3 == 0))
                    || flags & PART_WALL_COLLISION_ON != 0
                {
                    // Size of particle...
                    let mut collide_distance = self.mem.get(part.width());
                    collide_distance *= 0.5;
                    let mut character: u16 = 0;
                    while character < MAX_CHARACTER {
                        let ch = Character::nth(character as u32);
                        if self.object.main_character_on[character as usize] != 0
                            && self.mem[ch.more_flags()] & MORE_FLAG_DOOR != 0
                            && self.mem.get(ch.invincible_timer()) == 0
                        {
                            // The character is an open/closed door...
                            // Open doors stop particless from going through 'em if the particle is too high up (like an
                            // arrow flying through the wall above the door)...
                            let x = self.mem.get(part.x()) - self.mem.get(ch.x());
                            let y = self.mem.get(part.y()) - self.mem.get(ch.y());
                            let mut distance = x * x + y * y;
                            let mut z = collide_distance + self.mem.get(ch.box_size());
                            z = z * z; // Minimum distance between two before a collision (squared to make check easier)
                            if distance < z {
                                // Then check the dot to divide the door in two (front and back)...
                                distance = self.mem.get(ch.front_x()) * x + self.mem.get(ch.front_y()) * y;
                                distance = collide_distance + 0.5 - distance;
                                if distance > 0.0 {
                                    // Particle is on the other side of the door...  Might be okay if the
                                    // door is open (Knock Out)...
                                    z = self.mem.get(ch.z()) + self.mem[ch.height()] as f32
                                        - (self.mem.get(part.z()) + self.mem.get(part.collision_size())); // Distance between particle and top of door passage (in feet)
                                    if self.mem[ch.default_action()] != ACTION_KNOCK_OUT || z < 0.0 {
                                        // We have a collision...  Run the bump event...
                                        if flags & PART_CHAR_COLLISION_ON != 0 {
                                            // Particle is some sort of attack particle...
                                            self.mem[part.event()] = EVENT_HIT_CHARACTER;
                                            let stuckto = self.mem.get(part.stuck_to()) & (MAX_CHARACTER - 1);

                                            // Particles that are stuck to door shouldn't hit it...  Otherwise arrows keep triggering a hit...
                                            if stuckto != character {
                                                // Check to see if the door is "blocking" (frame event flags on metal grate door - so it triggers a blocked hit animation...)
                                                let frame_event_flags: u8;
                                                let frame = self.mem.get(ch.frame());
                                                let mut data = self.model_slot_get_ptr(ch.base_model().ptr()) + 3;
                                                let num_base_model = self.mem[data] as u16;
                                                data += 1;
                                                let num_bone_frame = self.mem.u16(data);
                                                data += 2;
                                                data += 256;
                                                data += MAX_DDD_SHADOW_TEXTURE;
                                                data += num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
                                                if frame < num_bone_frame {
                                                    data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                                                    frame_event_flags = self.mem[data + 1];
                                                    if frame_event_flags & FRAME_EVENT_BLOCK != 0 {
                                                        self.mem[part.event()] = EVENT_BLOCKED;
                                                    }
                                                }

                                                let target = self.mem.get(part.target()) & (MAX_CHARACTER - 1);
                                                self.mem.set(part.target(), character); // Set the .target...
                                                self.fast_run_script(
                                                    self.object.main_particle_script_start[i as usize],
                                                    FAST_FUNCTION_EVENT,
                                                    part.ptr(),
                                                );
                                                self.mem.set(part.target(), target);
                                            }
                                        } else {
                                            // Particle is just a bouncy particle hitting into the door...
                                            self.mem[part.event()] = EVENT_HIT_WALL;
                                            self.fast_run_script(
                                                self.object.main_particle_script_start[i as usize],
                                                FAST_FUNCTION_EVENT,
                                                part.ptr(),
                                            );
                                        }
                                        // Don't bother with any further door collisions for this particle...
                                        character = MAX_CHARACTER;
                                    }
                                }
                            }
                        }
                        character += 1;
                    }
                }

                // Do particle-character collisions...
                if flags & PART_CHAR_COLLISION_ON != 0
                    && (flags & PART_SLOW_ON == 0 || self.engine.main_game_frame & 3 == 0)
                {
                    // Size of particle...
                    let mut collide_distance = self.mem.get(part.width());
                    collide_distance *= 0.5;
                    let mut j: u16 = 0;
                    while j < self.character.num_character_collision_list {
                        // Check teams...
                        let character = self.character.character_collision_list[j as usize];
                        let ch = Character::nth(character as u32);

                        // X and Y collision...
                        let x = self.mem.get(ch.x()) - self.mem.get(part.x());
                        let y = self.mem.get(ch.y()) - self.mem.get(part.y());
                        let mut distance = x * x + y * y;
                        let mut z = self.mem.get(ch.box_size());
                        z += collide_distance;
                        z = z * z; // distance to check square'd...
                        if distance < z {
                            distance = self.mem.get(ch.z()) - self.mem.get(part.z());
                            if distance < 0.0 {
                                distance = -(distance + self.mem[ch.height()] as f32);
                            }
                            if distance < collide_distance {
                                // Make sure character isn't invincible, or the particle's owner...
                                // ((character.invincible == 0) || (part.flags & PART_IGNORE_INTIMER)) && (((particle.owner != character.index) && (particle.owner != character.rider)) || ((particle.flags & PART_HIT_OWNER_ON) && !(character.vflags & VIRTUE_FLAG_IMMUNE)) )
                                if (self.mem.get(ch.invincible_timer()) == 0
                                    || self.mem.get(part.flags()) & PART_IGNORE_INTIMER != 0)
                                    && ((self.mem.get(part.owner()) != character
                                        && self.mem.get(part.owner()) != self.mem.get(ch.rider()))
                                        || (self.mem.get(part.flags()) & PART_HIT_OWNER_ON != 0
                                            && self.mem[ch.virtue_flags()] & VIRTUE_FLAG_IMMUNE == 0))
                                {
                                    // Make sure the particle is still on...  May have poofed on a wall...  Also make sure it's still doing collisions...
                                    if self.object.main_particle_on[i as usize] != 0
                                        && self.mem.get(part.flags()) & PART_CHAR_COLLISION_ON != 0
                                    {
                                        // We have a particle-character collision...  Need some sort of callback...
                                        self.mem[part.event()] = EVENT_HIT_CHARACTER;

                                        // But the particle might've been blocked...  Check for that...
                                        // Need to get the frame event flags...
                                        let mut frame_event_flags: u8 = 0;
                                        let frame = self.mem.get(ch.frame());
                                        let mut data = self.model_slot_get_ptr(ch.base_model().ptr()) + 3;
                                        let num_base_model = self.mem[data] as u16;
                                        data += 1;
                                        let num_bone_frame = self.mem.u16(data);
                                        data += 2;
                                        data += 256;
                                        data += MAX_DDD_SHADOW_TEXTURE;
                                        data += num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
                                        if frame < num_bone_frame {
                                            data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                                            frame_event_flags = self.mem[data + 1];
                                        }
                                        if frame_event_flags & FRAME_EVENT_BLOCK != 0
                                            && self.mem.get(ch.petrify_timer()) == 0
                                        {
                                            // Character is trying to block particle collision...  Need to check facing against particle velocity...
                                            let joint_data = ch.front().ptr(); // Character forward normal vector
                                            if flags & PART_STUCK_ON != 0 {
                                                // Use stuck character's fore normal for particle direction...
                                                // stuckto and target_ch.ptr() here refers to the attacker (who's weapon the particle is stuck to)...
                                                let stuckto = self.mem.get(part.stuck_to()) & (MAX_CHARACTER - 1);
                                                let target_ch = Character::nth(stuckto as u32);
                                                scalar_xyz[X] = self.mem.get(target_ch.front_x());
                                                scalar_xyz[Y] = self.mem.get(target_ch.front_y());
                                                scalar_xyz[Z] = self.mem.get(target_ch.front_z());
                                            } else {
                                                // Use particle velocity for it's direction...
                                                scalar_xyz[X] = self.mem.get(part.velocity_x());
                                                scalar_xyz[Y] = self.mem.get(part.velocity_y());
                                                scalar_xyz[Z] = self.mem.get(part.velocity_z());
                                            }
                                            distance = scalar_xyz[X] * self.mem.f32(joint_data)
                                                + scalar_xyz[Y] * self.mem.f32(joint_data + 4)
                                                + scalar_xyz[Z] * self.mem.f32(joint_data + 8);
                                            if distance < 0.0 {
                                                // Character is facing particle...  Block was successful...
                                                self.mem[part.event()] = EVENT_BLOCKED;
                                                if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_MIRROR_DEFLECT != 0
                                                    && flags & PART_STUCK_ON == 0
                                                {
                                                    self.mem[part.event()] = EVENT_DEFLECTED;
                                                }

                                                // Tell character that block worked...
                                                self.mem[ch.event()] = EVENT_BLOCKED;
                                                self.fast_run_script(
                                                    self.object.main_character_script_start[character as usize],
                                                    FAST_FUNCTION_EVENT,
                                                    ch.ptr(),
                                                );
                                            }
                                        }
                                        if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_DEFLECT != 0
                                            && flags & PART_STUCK_ON == 0
                                        {
                                            self.mem[part.event()] = EVENT_DEFLECTED;
                                        }
                                        let target = self.mem.get(part.target()) & (MAX_CHARACTER - 1);
                                        self.mem.set(part.target(), character); // Temporarily set the .target...
                                        self.fast_run_script(
                                            self.object.main_particle_script_start[i as usize],
                                            FAST_FUNCTION_EVENT,
                                            part.ptr(),
                                        );
                                        self.mem.set(part.target(), target);
                                        if self.object.main_particle_on[i as usize] == 0 {
                                            // Handle poofing nicely...
                                            j = self.character.num_character_collision_list;
                                        }
                                    }
                                }
                            }
                        }
                        j += 1;
                    }
                }

                // Refresh timer...  Need to check if on in case it poofed...
                if self.mem.get(part.refresh_timer()) != 0 && self.object.main_particle_on[i as usize] != 0 {
                    self.mem.set(part.refresh_timer(), self.mem.get(part.refresh_timer()) - 1);
                    if self.mem.get(part.refresh_timer()) == 0 {
                        // Call the refresh function
                        self.fast_run_script(
                            self.object.main_particle_script_start[i as usize],
                            FAST_FUNCTION_REFRESH,
                            part.ptr(),
                        );
                    }
                }

                // Event timer...  Need to check if on in case it poofed...
                if self.mem.get(part.event_timer()) != 0 && self.object.main_particle_on[i as usize] != 0 {
                    self.mem.set(part.event_timer(), self.mem.get(part.event_timer()) - 1);
                    if self.mem.get(part.event_timer()) == 0 {
                        // Call the event handler...
                        self.mem[part.event()] = EVENT_TIMER;
                        self.fast_run_script(
                            self.object.main_particle_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            part.ptr(),
                        );
                    }
                }

                // Keep working on the same particle if it's flag'd to move extra fast...
                if flags & PART_FAST_ON != 0 {
                    fast_count += 1;
                    if fast_count < 1000 {
                        i -= 1;
                    } else {
                        // Uh, oh...  This particle was updated 1000 times, but it still hasn't
                        // Poof'd...  That's like a Shotgonne shootin' straight up or something...
                        // We'd better poof it automagically to make sure it's okay...
                        self.obj_destroy(part.ptr());
                        fast_count = 0;
                    }
                } else {
                    fast_count = 0;
                }
            }
            i += 1;
        }
    }
}
