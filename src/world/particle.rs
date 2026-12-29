// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const ATTACHED_SCALAR_MAX: f32 = 4.0;
pub const ATTACHED_SCALAR_MULTIPLY: f32 = 16.0;
pub const ATTACHED_SCALAR_DIVIDE: f32 = 0.0625;
pub const ATTACHED_SCALAR_ADD: i32 = 64;

// Native collision still stops a sword at an abrupt wall or a level floor.
// An attached blade may graze successive walkable stair treads as it sweeps.
fn walkable_steps(from: [f32; 2], to: [f32; 2], height: impl Fn(f32, f32) -> f32) -> bool {
    let length = (to[X] - from[X]).hypot(to[Y] - from[Y]);
    if !(0.5..=12.0).contains(&length) {
        return false;
    }
    let origin = height(from[X], from[Y]);
    let mut last = origin;
    let mut slope = false;
    let samples = (length * 4.0).ceil() as u32;
    for i in 1..=samples {
        let p = i as f32 / samples as f32;
        let floor = height(from[X] + (to[X] - from[X]) * p, from[Y] + (to[Y] - from[Y]) * p);
        if !floor.is_finite() || (floor - last).abs() > 1.25 {
            return false;
        }
        slope |= (floor - origin).abs() > 0.4;
        last = floor;
    }
    slope && (last - origin).abs() > 0.4
}

// JSOVJAG has a long body and raised head, but its movement cylinder must remain
// narrow enough to navigate. The tail is deliberately not a damage target.
fn jaguar_hurtbox_contact(offset: [f32; 3], front: [f32; 2], radius: f32) -> bool {
    let length = front[X].hypot(front[Y]);
    if length < 0.001 || !length.is_finite() {
        return false;
    }
    let [fx, fy] = front.map(|v| v / length);
    let along = offset[X] * fx + offset[Y] * fy;
    let side = offset[X] * fy - offset[Y] * fx;
    let radius = radius.max(0.0);
    // Along center, longitudinal half-size, lateral half-size, lower and upper Z.
    [
        (-2.60, 1.65, 2.00, 0.0, 3.50), // hindquarters
        (0.20, 2.50, 2.05, 0.0, 4.50),  // body
        (3.75, 1.40, 1.35, 1.6, 4.50),  // neck and head
    ]
    .iter()
    .any(|&(center, long, wide, low, high)| {
        offset[Z] + radius >= low && offset[Z] - radius <= high
            && ((along - center) / (long + radius)).powi(2)
                + (side / (wide + radius)).powi(2) <= 1.0
    })
}

#[cfg(test)]
#[test]
fn sovereign_jaguar_hurtbox_tracks_head_hips_and_facing_not_tail() {
    let contact = |p| jaguar_hurtbox_contact(p, [0.0, 1.0], 0.12);
    assert!(contact([0.0, 4.80, 3.0]));
    assert!(contact([0.0, -3.65, 1.0]));
    assert!(contact([1.9, 0.0, 3.2]));
    assert!(!contact([3.15, 0.0, 2.0]));
    assert!(!contact([0.0, -6.2, 2.0]));
    assert!(!contact([0.0, 4.8, 0.5]));
    assert!(!contact([0.0, 0.0, 5.0]));
    assert!(jaguar_hurtbox_contact([4.8, 0.0, 3.0], [1.0, 0.0], 0.12));
    assert!(!jaguar_hurtbox_contact([-6.2, 0.0, 2.0], [1.0, 0.0], 0.12));
}

// The Sentinel's bind mesh is 8.8 ft across its shoulders and arms, while
// the centered 2.7 ft movement cylinder is needed to navigate the portals.
// Add only a receiving volume around the visible arms; keep native hull
// contact as fallback, so prior close hits and movement are not weakened.
fn sentinel_extra_hurtbox(offset: [f32; 3], front: [f32; 2], radius: f32) -> bool {
    let length = front[X].hypot(front[Y]);
    if length < 0.001 || !length.is_finite() {
        return false;
    }
    let [fx, fy] = front.map(|v| v / length);
    let along = offset[X] * fx + offset[Y] * fy - 0.10;
    let side = offset[X] * fy - offset[Y] * fx;
    let radius = radius.max(0.0);
    [(1.0, 4.0, 3.90), (4.0, 7.6, 4.40), (7.6, 8.9, 4.0)]
        .iter()
        .any(|&(low, high, wide)| {
            offset[Z] + radius >= low && offset[Z] - radius <= high
                && (along / (2.1 + radius)).powi(2) + (side / (wide + radius)).powi(2) <= 1.0
        })
}

#[cfg(test)]
#[test]
fn sentinel_extra_hurtbox_matches_arms_without_widening_the_feet() {
    let contact = |point| sentinel_extra_hurtbox(point, [0.0, 1.0], 0.15);
    assert!(contact([4.15, 0.1, 6.0]));
    assert!(contact([-3.85, 0.0, 3.0]));
    assert!(!contact([4.15, 0.1, 0.5]));
    assert!(!contact([5.0, 0.1, 6.0]));
    assert!(!contact([0.0, 3.0, 6.0]));
    assert!(sentinel_extra_hurtbox([0.1, 4.15, 6.0], [1.0, 0.0], 0.15));
}

impl Game {
    fn particle_melee_on_steps(&self, index: u16, part: Particle, flags: u16) -> bool {
        if flags & PART_STUCK_ON == 0 {
            return false;
        }
        let attack = self.sdf_find_filetype("PATTACK", SDF_FILE_IS_RUN);
        if attack == NULL || self.object.main_particle_script_start[index as usize] != self.sdf_index_get_data(attack) {
            return false;
        }
        let owner = self.mem.get(part.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 {
            return false;
        }
        let owner = Character::nth(owner as u32);
        let from = [self.mem.get(owner.x()), self.mem.get(owner.y())];
        let to = [self.mem.get(part.x()), self.mem.get(part.y())];
        walkable_steps(from, to, |x, y| self.room_heightmap_height(self.common.roombuffer, x, y))
    }
}

#[cfg(test)]
#[test]
fn melee_step_collision_keeps_real_floor_and_walls() {
    let from = [0.0, 0.0];
    let to = [5.0, 0.0];
    assert!(!walkable_steps(from, to, |_, _| 0.0));
    assert!(walkable_steps(from, to, |x, _| (x / 1.4).floor()));
    assert!(walkable_steps(from, to, |x, _| -(x / 1.4).floor()));
    assert!(!walkable_steps(from, to, |x, _| if x > 2.0 { 4.0 } else { 0.0 }));
}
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

    /// A settled coin can touch the same walkable step as a player's collision
    /// circle even when the player's feet are above the small flat coin. Keep
    /// the existing horizontal collision, money event and ownership checks.
    fn settled_coin_touches_step(&self, ch: Character, part: Particle, script: Ptr) -> bool {
        use crate::world::character_update::CLIMB_HEIGHT;
        let flags = self.mem.get(part.flags());
        if flags & (PART_SLOW_ON | PART_FLAT_ON | PART_CHAR_COLLISION_ON)
            != (PART_SLOW_ON | PART_FLAT_ON | PART_CHAR_COLLISION_ON)
            || flags & (PART_GRAVITY_ON | PART_WALL_COLLISION_ON | PART_STUCK_ON) != 0
            || self.mem[ch.team()] != TEAM_GOOD
            || self.mem.get(ch.flags()) & CHAR_ON_GROUND == 0
        {
            return false;
        }
        let index = self.sdf_find_filetype("PCOIN", SDF_FILE_IS_RUN);
        if index == NULL || self.sdf_index_get_data(index) != script {
            return false;
        }
        let [x, y, z] = [ch.x(), ch.y(), ch.z()].map(|field| self.mem.get(field));
        let [cx, cy, cz] = [part.x(), part.y(), part.z()].map(|field| self.mem.get(field));
        let floor = |x, y| self.room_heightmap_height(self.common.roombuffer, x, y);
        let coin_floor = floor(cx, cy);
        let player_floor = floor(x, y);
        let support = self.mem.get(ch.floor_z());
        if coin_floor <= -ROOM_HEIGHTMAP_Z
            || player_floor <= -ROOM_HEIGHTMAP_Z
            || (cz - coin_floor).abs() > 0.4
            || (z - support).abs() > 0.3
            || (support - coin_floor).abs() > CLIMB_HEIGHT
            || (player_floor - coin_floor).abs() > CLIMB_HEIGHT
        {
            return false;
        }
        // A wall or a gap between the two is not a reachable step. A narrow
        // solid door may not be represented in the floor heightmap.
        let low = coin_floor.min(player_floor) - 0.25;
        let high = coin_floor.max(support).max(player_floor) + 0.125;
        if !(1..8).all(|i| {
            let t = i as f32 / 8.0;
            let h = floor(cx + (x - cx) * t, cy + (y - cy) * t);
            h >= low && h <= high
        }) {
            return false;
        }
        for door in (0..MAX_CHARACTER as u32).map(Character::nth) {
            if self.object.main_character_on[door.number() as usize] == 0
                || self.mem[door.more_flags()] & MORE_FLAG_DOOR == 0
                || self.mem[door.default_action()] == ACTION_KNOCK_OUT
            {
                continue;
            }
            let [dx, dy] = [self.mem.get(door.x()), self.mem.get(door.y())];
            let [fx, fy] = [self.mem.get(door.front_x()), self.mem.get(door.front_y())];
            let a = (cx - dx) * fx + (cy - dy) * fy;
            let b = (x - dx) * fx + (y - dy) * fy;
            if a * b <= 0.0 && (a - b).abs() > 0.0001 {
                let t = a / (a - b);
                let rx = cx + (x - cx) * t - dx;
                let ry = cy + (y - cy) * t - dy;
                if rx * rx + ry * ry < self.mem.get(door.box_size()).powi(2) {
                    return false;
                }
            }
        }
        true
    }

    /// This function moves the particles in the room, calls their refreshes, updates
    /// timers, etc.
    pub fn particle_update_all(&mut self) {
        self.thrown_update();
        let jaguar_index = self.sdf_find_filetype("CSOVJAG", SDF_FILE_IS_RUN);
        let jaguar_script = if jaguar_index == NULL { NULL } else { self.sdf_index_get_data(jaguar_index) };
        let sentinel_index = self.sdf_find_filetype("CWTSENT", SDF_FILE_IS_RUN);
        let sentinel_script = if sentinel_index == NULL { NULL } else { self.sdf_index_get_data(sentinel_index) };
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
                    if z > self.mem.get(part.z()) - self.mem.get(part.collision_size())
                        && !self.particle_melee_on_steps(i, part, flags)
                    {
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

                        // Boss-specific receiving shapes keep their separate movement cylinders.
                        // Character movement, other actors and the native hit/block events stay unchanged.
                        let actor_contact = if jaguar_script != NULL
                            && self.object.main_character_script_start[character as usize] == jaguar_script
                        {
                            Some(jaguar_hurtbox_contact(
                                [
                                    self.mem.get(part.x()) - self.mem.get(ch.x()),
                                    self.mem.get(part.y()) - self.mem.get(ch.y()),
                                    self.mem.get(part.z()) - self.mem.get(ch.z()),
                                ],
                                [self.mem.get(ch.front_x()), self.mem.get(ch.front_y())],
                                collide_distance,
                            ))
                        } else if sentinel_script != NULL
                            && self.object.main_character_script_start[character as usize] == sentinel_script
                            && sentinel_extra_hurtbox(
                                [
                                    self.mem.get(part.x()) - self.mem.get(ch.x()),
                                    self.mem.get(part.y()) - self.mem.get(ch.y()),
                                    self.mem.get(part.z()) - self.mem.get(ch.z()),
                                ],
                                [self.mem.get(ch.front_x()), self.mem.get(ch.front_y())],
                                collide_distance,
                            )
                        {
                            Some(true)
                        } else {
                            None
                        };
                        // X and Y collision...
                        let x = self.mem.get(ch.x()) - self.mem.get(part.x());
                        let y = self.mem.get(ch.y()) - self.mem.get(part.y());
                        let mut distance = x * x + y * y;
                        let mut z = self.mem.get(ch.box_size());
                        z += collide_distance;
                        z = z * z; // distance to check square'd...
                        if actor_contact.unwrap_or(distance < z) {
                            distance = self.mem.get(ch.z()) - self.mem.get(part.z());
                            if distance < 0.0 {
                                distance = -(distance + self.mem[ch.height()] as f32);
                            }
                            if actor_contact.unwrap_or_else(|| {
                                distance < collide_distance
                                    || self.settled_coin_touches_step(
                                        ch,
                                        part,
                                        self.object.main_particle_script_start[i as usize],
                                    )
                            }) {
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
