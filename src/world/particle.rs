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

// Devourer supplied native reference geometry: raised torso, separate legs,
// shoulders and forearms. These conservative receiving lobes deliberately omit
// horns, tail and the broad wing membranes; movement/body contact stay unchanged.
fn devourer_hurtbox_contact(offset:[f32;3],front:[f32;2],radius:f32,form:u8)->bool {
    let length=front[X].hypot(front[Y]);
    if length < 0.001 || !length.is_finite() { return false; }
    let [fx,fy]=front.map(|v|v/length);
    let side=(offset[X]*fy-offset[Y]*fx).abs();
    let along=offset[X]*fx+offset[Y]*fy;
    let radius=radius.max(0.0);
    // Center of each symmetric pair (side, along), half sizes, vertical interval.
    // XYZ measured from delivered GLB reference meshes with the exact DDD scale.
    let lobes:&[(f32,f32,f32,f32,f32,f32)]=match form {
        0=>&[(1.35,0.1,1.02,1.13,0.12,3.7),(0.,0.05,1.48,1.12,2.9,5.7),
             (0.,0.08,2.23,1.47,4.3,7.55),(0.,1.35,1.2,1.55,5.9,8.55),
             (2.85,0.35,1.20,1.00,4.4,7.6),(3.85,0.82,1.11,1.55,3.15,5.4),
             (4.25,2.35,0.98,1.00,2.68,4.4),(1.9,2.9,0.85,1.35,2.4,3.8)],
        1=>&[(1.48,0.16,1.11,1.18,0.1,3.45),(0.,0.05,1.55,1.23,2.45,5.4),
             (0.,0.03,2.23,1.53,3.5,6.8),(0.,1.5,1.26,1.53,4.8,7.6),
             (2.65,0.44,1.18,1.12,3.38,7.05),(3.65,0.95,1.30,1.48,2.0,4.6),
             (3.92,2.70,1.15,1.08,1.4,3.25)],
        2=>&[(0.75,-0.35,0.68,1.4,0.63,4.9),(0.,0.12,0.9,0.95,4.3,7.05),
             (0.,0.0,1.31,1.11,5.5,8.68),(0.,0.7,1.15,1.55,7.3,10.25),
             (1.9,-0.47,0.94,1.25,5.85,8.45),(2.76,0.4,0.86,1.25,4.65,6.9),
             (3.45,1.9,0.81,0.83,3.76,5.25)],
        _=>return false,
    };
    lobes.iter().any(|&(x,y,rx,ry,low,high)|
        offset[Z]+radius>=low && offset[Z]-radius<=high
        && ((side-x)/(rx+radius)).powi(2)+((along-y)/(ry+radius)).powi(2)<=1.0)
}

#[cfg(test)]
mod devourer_receiving_tests {
    use super::*;
    use crate::world::test_room::TestRoom;
    // Measured shoulder, head/upper torso, non-damaging wing and empty foot area.
    const PROBES:[[( [f32;3],bool);5];3]=[
        [([3.2,0.3,5.7],true),([-3.2,0.3,5.7],true),([0.,1.,8.1],true),([5.5,-4.,8.],false),([3.7,0.,0.4],false)],
        [([3.2,0.4,4.5],true),([-3.2,0.4,4.5],true),([0.,1.2,7.2],true),([5.6,-3.,7.],false),([3.8,0.,0.4],false)],
        [([2.4,-0.3,6.8],true),([-2.4,-0.3,6.8],true),([0.,0.6,9.0],true),([5.6,-4.,8.],false),([3.0,0.,0.4],false)],
    ];
    #[test]
    fn devourer_lobes_follow_orientation_and_exclude_wings() {
        for (form,probes) in PROBES.into_iter().enumerate() {
            for (p,expected) in probes {
                assert_eq!(devourer_hurtbox_contact(p,[0.,1.],0.15,form as u8),expected,"form {form} {p:?}");
                assert_eq!(devourer_hurtbox_contact([p[Y],-p[X],p[Z]],[1.,0.],0.15,form as u8),expected);
            }
        }
    }
    #[test]
    fn devourer_native_projectiles_receive_visible_body_without_invisible_wing_or_feet() {
        let mut room=TestRoom::new();
        for (form,probes) in PROBES.into_iter().enumerate() {
            for spin in [16384u16,0u16] {
                for (point,expected) in probes {
                    room.obj_setup();
                    let hero=room.victim([0.,20.]);
                    let boss=room.spawn("CDEVOUR",[0.,0.],TEAM_MONSTER,(form as u8)<<6);
                    for _ in 0..120 {
                        if room.mem[boss.ai_state()]==1 {break;}
                        room.run(1);
                    }
                    assert_eq!(room.mem[boss.ai_state()],1,"actual authored arrival finishes");
                    room.mem.set(boss.ai_timer(),60000);
                    room.mem.set(boss.spin(),spin);
                    room.mem.set(boss.invincible_timer(),0);
                    room.run(1);
                    let p=room.place(boss);
                    let mut front=[room.mem.get(boss.front_x()),room.mem.get(boss.front_y())];
                    let n=front[X].hypot(front[Y]); assert!(n>0.9); front=front.map(|x|x/n);
                    let side=[front[Y],-front[X]];
                    let sign=if point[X]<0. {-1.} else {1.};
                    let x=p[X]+side[X]*(point[X]+sign)+front[X]*point[Y];
                    let y=p[Y]+side[Y]*(point[X]+sign)+front[Y]*point[Y];
                    let z=room.mem.get(boss.z())+point[Z];
                    room.mem[hero.dexterity()]=50;
                    let before=room.mem[boss.hits()];
                    let script=room.file("PARROW",SDF_FILE_IS_RUN);
                    room.object.global_spawn_team=TEAM_GOOD;
                    room.object.global_spawn_owner=hero.number();
                    room.object.global_spawn_target=MAX_CHARACTER;
                    let arrow=Particle::from_ptr(room.obj_spawn(PARTICLE,x,y,z,script,MAX_PARTICLE)).unwrap();
                    room.mem.set(arrow.width(),0.3);
                    room.mem.set(arrow.flags(),PART_CHAR_COLLISION_ON|PART_SPIN_ON);
                    room.mem.set(arrow.velocity_x(),-side[X]*sign);
                    room.mem.set(arrow.velocity_y(),-side[Y]*sign);
                    room.mem.set(arrow.velocity_z(),0.);
                    room.character_collide_all();
                    assert!(room.character.character_collision_list[..room.character.num_character_collision_list as usize].contains(&boss.number()));
                    room.particle_update_all();
                    assert_eq!(room.mem[boss.hits()]<before,expected,"form {form} spin {spin} point {point:?}");
                    assert_eq!(room.mem.get(boss.box_size()),[1.95,1.75,1.25][form]);
                    assert_eq!(room.mem[boss.height()],[8,7,6][form]);
                }
            }
        }
    }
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

// Brute remake R1's arms overhang its existing 2.8 ft movement cylinder.
// Bind slices at Z 2.5..6.5 show distinct forearms, elbows and asymmetric
// shoulders. Add narrow receiving-only lobes, without treating the hammer
// as a target or widening its feet. Keep existing native core hits.
fn brute_remake_extra_hurtbox(offset: [f32; 3], front: [f32; 2], radius: f32) -> bool {
    let length = front[X].hypot(front[Y]);
    if length < 0.001 || !length.is_finite() {
        return false;
    }
    let [fx, fy] = front.map(|v| v / length);
    let along = offset[X] * fx + offset[Y] * fy;
    let side = offset[X] * fy - offset[Y] * fx;
    let radius = radius.max(0.0);
    let (shoulder_side, shoulder_y, shoulder_width, shoulder_depth) =
        if side >= 0.0 { (3.15, 0.30, 0.82, 1.45) } else { (3.05, 0.0, 0.65, 1.0) };
    // Lower/upper Z, lateral center, anterior center, lateral/depth radii.
    [
        (2.15, 3.75, 3.48, 1.12, 1.10, 1.30),
        (3.45, 5.20, 3.40, 0.35, 1.05, 1.25),
        (5.00, 6.85, shoulder_side, shoulder_y, shoulder_width, shoulder_depth),
    ]
    .iter()
    .any(|&(low, high, center, forward, wide, deep)| {
        offset[Z] + radius >= low && offset[Z] - radius <= high
            && ((side.abs() - center) / (wide + radius)).powi(2)
                + ((along - forward) / (deep + radius)).powi(2) <= 1.0
    })
}

#[cfg(test)]
mod brute_remake_receiving_tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    // These local points are within actual bind mesh cross sections, not
    // its bounding box. The last two points lie outside every body triangle.
    const PROBES: [([f32; 3], bool); 7] = [
        ([0.0, 0.0, 4.0], true),
        ([3.8, 0.95, 4.0], true),
        ([-3.8, 0.65, 4.0], true),
        ([3.55, 0.3, 6.0], true),
        ([-3.25, 0.4, 6.0], true),
        ([5.2, 0.0, 4.0], false),
        ([3.8, 0.0, 0.5], false),
    ];

    #[test]
    fn brute_remake_arm_lobes_follow_heading_without_widening_feet() {
        for (p, expected) in PROBES.into_iter().skip(1) {
            assert_eq!(brute_remake_extra_hurtbox(p, [0.0, 1.0], 0.15), expected, "{p:?}");
            assert_eq!(brute_remake_extra_hurtbox([p[Y], -p[X], p[Z]], [1.0, 0.0], 0.15), expected);
        }
    }

    #[test]
    fn brute_remake_native_arrows_hit_actual_shoulders_and_arms_not_air() {
        let mut room = TestRoom::new();
        for spin in [16384u16, 0u16] {
            for (offset, expected) in PROBES {
                room.obj_setup();
                let hero = room.victim([0.0, 12.0]);
                let brute = room.creature("CDWBRUTE", [0.0, 0.0]);
                room.mem.set(brute.ai_timer(), 60000);
                room.run(160);
                let [bx, by] = room.place(brute);
                room.mem.set(brute.goto_x(), bx);
                room.mem.set(brute.goto_y(), by);
                room.mem.set_floats(brute.velocity_x().ptr(), &[0.0; 3]);
                room.mem.set(brute.ai_timer(), 60000);
                room.mem.set(brute.spin(), spin);
                room.run(1); // regenerate the same actual actor basis used by rendering
                assert_eq!(room.model_slot_get_ptr(brute.base_model().ptr()), room.file("KBRANIM", SDF_FILE_IS_RDY));
                assert_eq!(room.mem.get(brute.invincible_timer()), 0);
                assert_eq!(room.mem.get(brute.no_collision_timer()), 0);
                assert_eq!(room.mem.get(brute.flags()) & CHAR_NO_COLLISION, 0);
                let [bx, by] = room.place(brute);
                let side = [room.mem.get(brute.side_x()), room.mem.get(brute.side_y())];
                let front = [room.mem.get(brute.front_x()), room.mem.get(brute.front_y())];
                // CDWBRUTE.Refresh multiplies every rendered basis component by
                // BIG_SCALE=1.40 after character_make_matrix creates unit axes.
                // The measured probe coordinates are already scaled world feet,
                // so use the actual orientation but remove this scale exactly once.
                let side_len = side[X].hypot(side[Y]);
                let front_len = front[X].hypot(front[Y]);
                assert!((side_len - 1.40).abs() < 0.01, "spin {spin}, side {side:?}");
                assert!((front_len - 1.40).abs() < 0.01, "spin {spin}, front {front:?}");
                let side = side.map(|v| v / side_len);
                let front = front.map(|v| v / front_len);
                assert!((side[X] * front[X] + side[Y] * front[Y]).abs() < 0.01);
                assert!((side[X] - front[Y]).abs() < 0.01 && (side[Y] + front[X]).abs() < 0.01);
                if spin == 16384 { assert!(front[Y] > 0.8); } else { assert!(front[X] > 0.8); }
                let direction = if offset[X] < 0.0 { -1.0 } else { 1.0 };
                let x = bx + side[X] * (offset[X] + direction) + front[X] * offset[Y];
                let y = by + side[Y] * (offset[X] + direction) + front[Y] * offset[Y];
                let z = room.mem.get(brute.z()) + offset[Z];
                room.mem[hero.dexterity()] = 50;
                let before = room.mem[brute.hits()];
                let script = room.file("PARROW", SDF_FILE_IS_RUN);
                room.object.global_spawn_team = TEAM_GOOD;
                room.object.global_spawn_owner = hero.number();
                room.object.global_spawn_target = MAX_CHARACTER;
                let arrow = Particle::from_ptr(room.obj_spawn(PARTICLE, x, y, z, script, MAX_PARTICLE)).unwrap();
                room.mem.set(arrow.width(), 0.3);
                room.mem.set(arrow.flags(), PART_CHAR_COLLISION_ON | PART_SPIN_ON);
                room.mem.set(arrow.velocity_x(), -side[X] * direction);
                room.mem.set(arrow.velocity_y(), -side[Y] * direction);
                room.mem.set(arrow.velocity_z(), 0.0);
                assert_eq!(room.mem.get(arrow.owner()), hero.number());
                assert_eq!(room.mem[arrow.team()], TEAM_GOOD);
                room.character_collide_all();
                assert!(room.character.character_collision_list[..room.character.num_character_collision_list as usize]
                    .contains(&brute.number()));
                room.particle_update_all();
                assert_eq!(room.mem[brute.hits()] < before, expected, "spin {spin} local {offset:?}");
                assert!((room.mem.get(brute.box_size()) - 2.8).abs() < 0.001);
                assert_eq!(room.mem[brute.height()], 8);
            }
        }
    }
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
    // The three Waystone R1 atlases share native 512-square texture sheets.
    // Only the two exact visual scripts and a tagged frame can request UV
    // subrectangles. The default texture corners of every other particle
    // remain untouched (including original virtue/quest particles).
    pub(super) fn waystone_particle_uv(&self, part: Particle, image: Ptr) -> Option<[f32; 8]> {
        let frame = self.mem[part.misc(5)].checked_sub(240)?;
        let script = *self.object.main_particle_script_start.get(part.number() as usize)?;
        let is_script = |name: &str| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
            index != NULL && self.sdf_index_get_data(index) == script
        };
        let is_image = |name: &str| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RGB);
            index != NULL && self.sdf_index_get_data(index) == image
        };
        let (x, y, w, h) = if is_script("PVIRTUE") && is_image("=KWSTONE") && frame < 4 {
            (4 + (frame & 1) as u32 * 256, 4 + (frame >> 1) as u32 * 256, 248, 248)
        } else if is_script("PWSTNFX") && is_image("=KWPOINT") && matches!(frame, 0 | 4 | 6 | 7 | 8) {
            (4 + (frame & 7) as u32 * 64, 388 + (frame >> 3) as u32 * 64, 56, 56)
        } else if is_script("PWSTNFX") && is_image("LITEKWRN") && frame < 12 {
            (4 + (frame & 3) as u32 * 128, 4 + (frame >> 2) as u32 * 128, 120, 120)
        } else {
            return None;
        };
        let u0 = (x as f32 + 0.5) / 512.0;
        let v0 = (y as f32 + 0.5) / 512.0;
        let u1 = ((x + w) as f32 - 0.5) / 512.0;
        let v1 = ((y + h) as f32 - 0.5) / 512.0;
        Some([u0,v0,u1,v0,u1,v1,u0,v1])
    }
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
        let corner_texpos = if let Some(uv) = self.waystone_particle_uv(part, texture) {
            let at = self.mem.alloca(32);
            self.mem.set_floats(at, &uv);
            at
        } else {
            TEXPOS_CORNER_XY
        };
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
                self.display_texpos(corner_texpos);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) + self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) + self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(corner_texpos + 8);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) + self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(corner_texpos + 16);
                self.display_vertex(last_xyz);

                self.mem.set_f32(last_xyz, self.mem.get(part.x()) - self.mem.f32(line_xyz) - self.mem.f32(offset_xyz));
                self.mem.set_f32(
                    last_xyz + 4,
                    self.mem.get(part.y()) - self.mem.f32(line_xyz + 4) - self.mem.f32(offset_xyz + 4),
                );
                self.display_texpos(corner_texpos + 24);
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
                    self.display_texpos(corner_texpos);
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
                    self.display_texpos(corner_texpos + 8);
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
                    self.display_texpos(corner_texpos + 16);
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
                    self.display_texpos(corner_texpos + 24);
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
                self.display_texpos(corner_texpos);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.get(part.x()) + self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.get(part.y()) + self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.get(part.z()) + self.mem.f32(offset_xyz + 8));
                self.display_texpos(corner_texpos + 8);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.f32(last_xyz) + self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(last_xyz + 4) + self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.f32(last_xyz + 8) + self.mem.f32(offset_xyz + 8));
                self.display_texpos(corner_texpos + 16);
                self.display_vertex(line_xyz);

                self.mem.set_f32(line_xyz, self.mem.f32(last_xyz) - self.mem.f32(offset_xyz));
                self.mem.set_f32(line_xyz + 4, self.mem.f32(last_xyz + 4) - self.mem.f32(offset_xyz + 4));
                self.mem.set_f32(line_xyz + 8, self.mem.f32(last_xyz + 8) - self.mem.f32(offset_xyz + 8));
                self.display_texpos(corner_texpos + 24);
                self.display_vertex(line_xyz);
                display_end();
            }
        }
        self.mem.leave(stack);
    }

    // Only the five ITALK expression glyphs are interface overlays. Other
    // PEXCLAIM users (NPC reactions and item effects) keep normal depth.
    pub(crate) fn talk_overlay_particles(&self) -> Vec<u16> {
        let script = self.sdf_find_filetype("PEXCLAIM", SDF_FILE_IS_RUN);
        if script == NULL { return Vec::new(); }
        let run = self.sdf_index_get_data(script);
        let mut candidates = (0..MAX_PARTICLE).filter(|&i| {
            self.object.main_particle_on[i as usize] != 0
                && self.object.main_particle_script_start[i as usize] == run
        }).peekable();
        if candidates.peek().is_none() { return Vec::new(); }
        let images = ["=ASK", "=CHARGE", "=FOLLOW", "=STAND", "=THROUGH", "=GHEART"].map(|name| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RGB);
            if index == NULL { NULL } else { self.sdf_index_get_data(index) }
        });
        candidates.filter(|&i| {
            let image = self.model_slot_get_ptr(Particle::nth(i as u32).image().ptr());
            image != NULL && images.contains(&image)
        }).collect()
    }

    pub(crate) fn particle_draw_talk_overlay(&mut self, talk: &[u16]) {
        if talk.is_empty() { return; }
        crate::graphics::gl::with_world_overlay(true, false, || {
            for &i in talk { self.particle_draw(Particle::nth(i as u32)); }
        });
    }

    /// This function draws all of the particles in the room that are below the water level...
    pub fn particle_draw_below_water(&mut self, talk: &[u16]) {
        // Change some display settings...
        display_cull_off();
        display_zbuffer_write_off();

        // Draw all of the transparent alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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
    pub fn particle_draw_above_water(&mut self, talk: &[u16]) {
        // Change some display settings...
        display_cull_off();
        display_zbuffer_write_off();

        // Draw all of the transparent alpha particles...
        display_blend_trans();
        for i in 0..MAX_PARTICLE {
            let part = Particle::nth(i as u32);
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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
            if self.object.main_particle_on[i as usize] != 0 && !talk.contains(&i)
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

    /// PATTACK rejects a rear contact before any damage or weapon side effect.
    /// Record only an accepted hostile/neutral/friendly physical contact;
    /// zero damage due to defense still consumes this blade's contact.
    fn record_weapon_contact(&mut self, part: Particle, target: Character) {
        if !self.object.weapon_contacts.registered(part.number()) || self.mem[part.event()] != EVENT_HIT_CHARACTER {
            return;
        }
        let owner = self.mem.get(part.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 {
            return;
        }
        if self.mem.get(part.flags()) & PART_STUCK_ON != 0 {
            let owner = Character::nth(owner as u32);
            let x = self.mem.get(target.x()) - self.mem.get(owner.x());
            let y = self.mem.get(target.y()) - self.mem.get(owner.y());
            if x * self.mem.get(owner.front_x()) + y * self.mem.get(owner.front_y()) < 0.0 {
                return;
            }
        }
        self.object.weapon_contacts.record(part.number(), target.number());
    }

    /// Gate only three original, repeatedly colliding spell particles, only
    /// for local player attacks on the newly introduced bosses. Do not give
    /// the boss invulnerability: another player, kind or normal projectile can
    /// still hit immediately. Preserve reflection and non-damaging contacts.
    fn allow_persistent_boss_spell_contact(&mut self, part: Particle, victim: Character, scripts: [Ptr; 3]) -> bool {
        let script = self.object.main_particle_script_start[part.number() as usize];
        let Some(kind) = scripts.iter().position(|&p| p != NULL && p == script) else {return true;};
        // Flame wall's native EVENT_DEFLECTED still inflicts contact damage.
        // Poison dust ignores deflection and lightning reflects, so those
        // contacts must be allowed through without consuming a damage window.
        if self.mem[part.event()] == EVENT_DEFLECTED && kind != 0 {return true;}
        let owner = self.mem.get(part.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0
            || !self.is_local_player(owner as i32) || self.mem[part.team()] != TEAM_GOOD
            || self.mem[victim.team()] != TEAM_MONSTER || self.mem[victim.hits()] == 0 {
            return true;
        }
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + u32::from(victim.number())*8, 8);
        if !matches!(name, b"CKRATK\0\0" | b"CKGRAVE\0" | b"CGURMFR\0"
            | b"CSOVJAG\0" | b"CJROOTBS" | b"CDWEAVE\0" | b"CDTOMB\0\0"
            | b"CDWBRUTE" | b"CWTSENT\0" | b"CWTMAGUS" | b"CHOLLOW\0" | b"CDEVOUR\0") {
            return true;
        }
        self.object.persistent_spell_contacts.allow(owner, victim.number(), kind as u8, self.engine.main_game_frame)
    }

    /// PFSTORM has already accepted a physical hit and rejected reflection:
    /// let it play its ordinary impact effect even when the damage/burn is
    /// limited. Ordinary mobs, legacy boss hurt immunity, and NPC casts are
    /// untouched. Reuse the existing room-local generation-safe pair ledger.
    pub(super) fn allow_firestorm_boss_impact(&mut self, victim: Character, value: i32) -> bool {
        let Some(part) = Particle::from_ptr(self.script.current_object_data) else {return false;};
        let index = self.sdf_find_filetype("PFSTORM", SDF_FILE_IS_RUN);
        if index == NULL || self.object.main_particle_on[part.number() as usize] == 0
            || self.object.main_particle_script_start[part.number() as usize] != self.sdf_index_get_data(index)
            || self.mem[part.event()] != EVENT_HIT_CHARACTER
            || self.mem[part.misc(6)] != 0
            || self.mem.get(part.target()) != victim.number()
            || i32::from(self.mem.get(part.owner())) != value {return false;}
        let owner = self.mem.get(part.owner());
        if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0
            || !self.is_local_player(owner as i32) || self.mem[part.team()] != TEAM_GOOD
            || self.mem[victim.team()] != TEAM_MONSTER || self.mem[victim.hits()] == 0 {
            return true;
        }
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(victim.number())*8,8);
        if !matches!(name,b"CKRATK\0\0"|b"CKGRAVE\0"|b"CGURMFR\0"|b"CSOVJAG\0"
            |b"CJROOTBS"|b"CDWEAVE\0"|b"CDTOMB\0\0"|b"CDWBRUTE"
            |b"CWTSENT\0"|b"CWTMAGUS"|b"CHOLLOW\0"|b"CDEVOUR\0") {
            return true;
        }
        self.object.persistent_spell_contacts.allow(owner,victim.number(),3,self.engine.main_game_frame)
    }

    /// This function moves the particles in the room, calls their refreshes, updates
    /// timers, etc.
    pub fn particle_update_all(&mut self) {
        self.thrown_update();
        let persistent_spell_scripts = ["PFWALL", "PDUST", "PZAPPY"].map(|name| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
            if index == NULL { NULL } else { self.sdf_index_get_data(index) }
        });
        let jaguar_index = self.sdf_find_filetype("CSOVJAG", SDF_FILE_IS_RUN);
        let jaguar_script = if jaguar_index == NULL { NULL } else { self.sdf_index_get_data(jaguar_index) };
        let sentinel_index = self.sdf_find_filetype("CWTSENT", SDF_FILE_IS_RUN);
        let sentinel_script = if sentinel_index == NULL { NULL } else { self.sdf_index_get_data(sentinel_index) };
        let brute_index = self.sdf_find_filetype("CDWBRUTE", SDF_FILE_IS_RUN);
        let brute_script = if brute_index == NULL { NULL } else { self.sdf_index_get_data(brute_index) };
        let brute_art_index = self.sdf_find_filetype("KBRANIM", SDF_FILE_IS_RDY);
        let brute_art = if brute_art_index == NULL { NULL } else { self.sdf_index_get_data(brute_art_index) };
        let gurm_index = self.sdf_find_filetype("CGURMFR", SDF_FILE_IS_RUN);
        let gurm_script = if gurm_index == NULL { NULL } else { self.sdf_index_get_data(gurm_index) };
        let hollow_index = self.sdf_find_filetype("CHOLLOW", SDF_FILE_IS_RUN);
        let hollow_script = if hollow_index == NULL { NULL } else { self.sdf_index_get_data(hollow_index) };
        let devourer_index = self.sdf_find_filetype("CDEVOUR", SDF_FILE_IS_RUN);
        let devourer_script = if devourer_index == NULL { NULL } else { self.sdf_index_get_data(devourer_index) };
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
                                            if stuckto != character && !self.object.weapon_contacts.already_hit(i, character) {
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
                                                self.record_weapon_contact(part, ch);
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
                        } else if brute_script != NULL && brute_art != NULL
                            && self.object.main_character_script_start[character as usize] == brute_script
                            && self.model_slot_get_ptr(ch.base_model().ptr()) == brute_art
                            && brute_remake_extra_hurtbox(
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
                        } else if gurm_script != NULL
                            && self.object.main_character_script_start[character as usize] == gurm_script
                        {
                            Some(super::gurmmeroff::hurtbox_contact(
                                [
                                    self.mem.get(part.x()) - self.mem.get(ch.x()),
                                    self.mem.get(part.y()) - self.mem.get(ch.y()),
                                    self.mem.get(part.z()) - self.mem.get(ch.z()),
                                ],
                                [self.mem.get(ch.front_x()), self.mem.get(ch.front_y())],
                                collide_distance,
                                self.mem.get(ch.frame()),
                            ))
                        } else if devourer_script != NULL
                            && self.object.main_character_script_start[character as usize] == devourer_script
                        {
                            Some(self.mem[ch.ai_state()] == 1 && devourer_hurtbox_contact(
                                [self.mem.get(part.x())-self.mem.get(ch.x()),
                                 self.mem.get(part.y())-self.mem.get(ch.y()),
                                 self.mem.get(part.z())-self.mem.get(ch.z())],
                                [self.mem.get(ch.front_x()),self.mem.get(ch.front_y())],
                                collide_distance,self.mem[ch.equip_colors(0)]>>6,
                            ))
                        } else if hollow_script != NULL
                            && self.object.main_character_script_start[character as usize] == hollow_script
                        {
                            Some(self.mem[ch.ai_state()] == 3 && super::hollow_king::hurtbox_contact(
                                [
                                    self.mem.get(part.x()) - self.mem.get(ch.x()),
                                    self.mem.get(part.y()) - self.mem.get(ch.y()),
                                    self.mem.get(part.z()) - self.mem.get(ch.z()),
                                ],
                                [self.mem.get(ch.front_x()), self.mem.get(ch.front_y())],
                                collide_distance,
                                self.mem[ch.chosen()],
                            ))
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
                                        && !self.object.weapon_contacts.already_hit(i, character)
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
                                        if !self.allow_persistent_boss_spell_contact(part, ch, persistent_spell_scripts) {
                                            j += 1;
                                            continue;
                                        }
                                        let target = self.mem.get(part.target()) & (MAX_CHARACTER - 1);
                                        self.mem.set(part.target(), character); // Temporarily set the .target...
                                        // Only attached native weapon events are enrolled. A
                                        // free arrow or cone/magic effect keeps its own behavior.
                                        self.record_weapon_contact(part, ch);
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

#[cfg(test)]
mod attached_weapon_contact_tests {
    use super::*;
    use crate::world::{object::{WeaponContacts, WeaponStrike}, test_room::TestRoom};

    #[test]
    fn one_native_weapon_event_hits_each_actor_once_with_slot_reuse_and_two_attackers() {
        let mut ledger = WeaponContacts::default();
        let event = WeaponStrike { owner: 1, tick: 100, frame: 45, bone: 2 };
        ledger.register(7, event);
        ledger.register(8, event); // multiple particles emitted by the same swing
        ledger.record(7, 12);
        assert!(ledger.already_hit(7, 12) && ledger.already_hit(8, 12));
        assert!(!ledger.already_hit(7, 13));
        ledger.record(8, 13); // chop through two distinct foes
        assert!(ledger.already_hit(7, 13));
        ledger.register(9, WeaponStrike { owner: 2, ..event });
        ledger.register(10, WeaponStrike { tick: 165, ..event });
        ledger.register(11, WeaponStrike { bone: 1, ..event });
        ledger.register(14, WeaponStrike { frame: 46, ..event });
        for p in [9, 10, 11, 14] { assert!(!ledger.already_hit(p, 12)); }
        ledger.register(15, event); // late duplicate inherits same strike's contacts
        assert!(ledger.already_hit(15, 12));
        assert!(ledger.forget_actor(12).is_empty()); // new creature in reused target slot
        assert!(!ledger.already_hit(7, 12) && !ledger.already_hit(8, 12));
        assert!(ledger.already_hit(7, 13));
        ledger.forget_particle(7);
        assert!(!ledger.already_hit(7, 13));
        assert!(ledger.forget_actor(1).contains(&8)); // completely new attacker in old slot
        assert!(!ledger.registered(8) && !ledger.registered(10));
        assert!(ledger.registered(9));
    }

    fn set_point(room: &mut TestRoom, ch: Character, [x, y]: [f32; 2]) {
        let z = room.room_heightmap_height(room.common.roombuffer, x, y);
        room.mem.set_floats(ch.ptr(), &[x, y, z, x, y]);
        room.mem.set(ch.floor_z(), z);
        room.mem.set_floats(ch.velocity_x().ptr(), &[0.0; 3]);
        room.mem.set(ch.spin(), 16384);
    }

    fn sword(room: &mut TestRoom, ch: Character) {
        room.mem[ch.strength()] = 50;
        room.mem[ch.dexterity()] = 15;
        room.equip(ch, 1, 152); // ordinary native chopping ISWORD
        room.equip(ch, 0, 0);
    }

    // damage_character spawns PNUMBER at the actual victim XY; its native
    // script never moves horizontally. Use that provenance, not global counts
    // which include real Jaguar contact damage to heroes and old/heal numbers.
    // Snapshot the slot, origin and value (not animated alpha or rising Z).
    type NumberBirth = (u16, u32, u32, u8);

    fn positive_numbers(room: &TestRoom) -> Vec<NumberBirth> {
        room.particles("PNUMBER").into_iter().filter_map(|p| {
            let amount = room.mem[p.number_shown()];
            (amount > 0).then(|| (p.number(), room.mem.get(p.x()).to_bits(), room.mem.get(p.y()).to_bits(), amount))
        }).collect()
    }

    fn new_jaguar_numbers(room: &TestRoom, jaguar: Character, previous: &mut Vec<NumberBirth>) -> Vec<u8> {
        let pos = room.place(jaguar);
        let all = positive_numbers(room);
        let mut result = Vec::new();
        for &birth in &all {
            if previous.contains(&birth) { continue; }
            let (_, x, y, amount) = birth;
            let x = f32::from_bits(x);
            let y = f32::from_bits(y);
            // Particle collision runs after native actor movement, and damage
            // uses the current victim position rather than the attack origin.
            if (x-pos[X]).hypot(y-pos[Y]) < 0.05 {
                result.push(amount);
            } else {
                eprintln!("non-Jaguar PNUMBER amount={amount} at [{x},{y}], Jaguar at {pos:?}");
            }
        }
        *previous = all;
        result
    }

    // Use the native action/reload gate rather than assuming that an arbitrary
    // number of simulation frames always finishes the preceding attack animation.
    fn wait_for_sword_ready(room: &mut TestRoom, hero: Character, jaguar: Character) {
        for _ in 0..240 {
            if room.mem.get(hero.reload_right_timer()) == 0
                && (matches!(room.mem[hero.action()], ACTION_STAND | ACTION_WALK | ACTION_JUMP) || room.mem[hero.action()] == ACTION_DOUBLE as u8)
                && room.particles("PATTACK").is_empty()
            {
                return;
            }
            room.run(1);
        }
        panic!("sword never recovered: action={} reload={} hero_hp={} jaguar_hp={} particles={}",
            room.mem[hero.action()], room.mem.get(hero.reload_right_timer()), room.mem[hero.hits()],
            room.mem[jaguar.hits()], room.particles("PATTACK").len());
    }

    fn native_sword_contact(room: &mut TestRoom, hero: Character, jaguar: Character) -> u8 {
        wait_for_sword_ready(room, hero, jaguar);
        set_point(room, hero, [0.0, 0.0]);
        set_point(room, jaguar, [0.0, 4.4]);
        room.run(2);
        assert!(room.mem.get(hero.front_y()) > 0.95, "hero faces target");
        assert_eq!(room.mem.get(jaguar.invincible_timer()), 0);
        assert_eq!(room.mem.get(hero.reload_right_timer()), 0);
        let before = room.mem[jaguar.hits()];
        let mut previous_numbers = positive_numbers(room);
        let start_tick = room.engine.main_game_frame;
        room.press(hero, 1);
        assert!(room.mem.get(hero.reload_right_timer()) > 0,
            "native sword action accepted: action={} hero_hp={}", room.mem[hero.action()], room.mem[hero.hits()]);
        room.release(hero, 1);
        let mut emitted = false;
        let mut jaguar_numbers = Vec::new();
        let mut first_damage = None;
        let mut last_hp = before;
        for _ in 0..80 {
            room.run(1);
            emitted |= room.particles("PATTACK").iter().any(|p| room.object.weapon_contacts.registered(p.number()));
            let hp = room.mem[jaguar.hits()];
            let numbers = new_jaguar_numbers(room, jaguar, &mut previous_numbers);
            assert_eq!(numbers.iter().map(|&n| u16::from(n)).sum::<u16>(), u16::from(last_hp.saturating_sub(hp)),
                "every native Jaguar damage number must match actual HP loss on this update");
            jaguar_numbers.extend(numbers);
            last_hp = hp;
            if hp < before {
                let first = *first_damage.get_or_insert(hp);
                assert_eq!(hp, first, "one swing must never drain HP on subsequent updates");
            }
        }
        let after = room.mem[jaguar.hits()];
        assert!(emitted, "independent native attack emitted no registered PATTACK at tick {start_tick}");
        assert!(after > 0 && after < before,
            "one real sword strike at tick {start_tick}, HP {before}->{after}; hero {:?} facing ({},{}), Jaguar {:?} facing ({},{}), action={} reload={}",
            room.place(hero), room.mem.get(hero.front_x()), room.mem.get(hero.front_y()),
            room.place(jaguar), room.mem.get(jaguar.front_x()), room.mem.get(jaguar.front_y()),
            room.mem[hero.action()], room.mem.get(hero.reload_right_timer()));
        assert_eq!(jaguar_numbers, vec![before-after], "one strike creates exactly one Jaguar damage number equal to real HP loss");
        assert_eq!(room.mem.get(jaguar.invincible_timer()), 0, "no global invincibility added");
        after
    }

    #[test]
    fn native_jaguar_sword_swing_damages_once_and_next_swing_is_independent() {
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0, 0.0], 0);
        sword(&mut room, hero);
        let jaguar = room.spawn("CSOVJAG", [0.0, 4.4], TEAM_MONSTER, 0);
        room.mem.set(jaguar.ai_timer(), 60000);
        set_point(&mut room, hero, [0.0, 0.0]);
        set_point(&mut room, jaguar, [0.0, 4.4]);
        room.run(5);
        let after = native_sword_contact(&mut room, hero, jaguar);
        wait_for_sword_ready(&mut room, hero, jaguar);
        assert_eq!(room.mem[jaguar.hits()], after, "no late repeat from the first swing");
        for p in room.particles("PNUMBER") { room.obj_destroy(p.ptr()); }
        assert!(native_sword_contact(&mut room, hero, jaguar) < after,
            "new independent swing can hit again");
    }

    #[test]
    fn native_two_local_sword_attackers_both_hit_the_jaguar_once() {
        let mut room = TestRoom::new();
        let first = room.spawn_player([-1.2, 0.0], 0);
        room.object.global_spawn_class = 0;
        let second = room.spawn("CPLAYER", [1.2,0.0], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
        room.input.player_device_type = [PLAYER_DEVICE_KEYBOARD, PLAYER_DEVICE_JOYSTICK_1, 0, 0];
        for h in [first, second] { sword(&mut room, h); }
        let jaguar = room.spawn("CSOVJAG", [0.0,4.4], TEAM_MONSTER, 0);
        room.mem.set(jaguar.ai_timer(), 60000);
        set_point(&mut room, first, [-1.2, 0.0]);
        set_point(&mut room, second, [1.2, 0.0]);
        set_point(&mut room, jaguar, [0.0,4.4]);
        room.run(5);
        let initial = room.mem[jaguar.hits()];
        let mut previous_numbers = positive_numbers(&room);
        let mut numbers = Vec::new();
        let mut hp = initial;
        room.press(first, 1);
        room.press(second, 1);
        for _ in 0..40 {
            room.run(1);
            let next = room.mem[jaguar.hits()];
            let emitted = new_jaguar_numbers(&room, jaguar, &mut previous_numbers);
            assert_eq!(emitted.iter().map(|&n| u16::from(n)).sum::<u16>(), u16::from(hp.saturating_sub(next)));
            numbers.extend(emitted);
            hp = next;
        }
        assert!(hp > 0 && hp < initial);
        assert_eq!(numbers.len(), 2, "one damage contact per local attacker, not one global cooldown");
        assert_eq!(numbers.iter().map(|&n| u16::from(n)).sum::<u16>(), u16::from(initial-hp));
        assert_eq!(room.mem.get(jaguar.invincible_timer()), 0);
    }

    #[test]
    fn native_two_distinct_arrows_in_one_tick_remain_independent() {
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0,12.0], 0);
        room.mem[hero.dexterity()] = 20;
        let jaguar = room.spawn("CSOVJAG", [0.0,0.0], TEAM_MONSTER, 0);
        room.mem.set(jaguar.ai_timer(), 60000);
        set_point(&mut room, jaguar, [0.0,0.0]);
        room.run(5);
        let [bx, by] = room.place(jaguar);
        let z = room.mem.get(jaguar.z()) + 2.0;
        let script = room.file("PARROW", SDF_FILE_IS_RUN);
        let before = room.mem[jaguar.hits()];
        for x in [bx-0.6,bx+0.6] {
            room.object.global_spawn_owner = hero.number();
            room.object.global_spawn_team = TEAM_GOOD;
            room.object.global_spawn_target = MAX_CHARACTER;
            let p = Particle::from_ptr(room.obj_spawn(PARTICLE, x, by+1.0, z, script, MAX_PARTICLE)).unwrap();
            room.mem.set(p.flags(), PART_CHAR_COLLISION_ON | PART_SPIN_ON);
            room.mem.set(p.width(), 0.3);
            room.mem.set(p.velocity_x(), 0.0);
            room.mem.set(p.velocity_y(), -1.0);
            room.mem.set(p.velocity_z(), 0.0);
            assert!(!room.object.weapon_contacts.registered(p.number()));
        }
        let mut previous_numbers = positive_numbers(&room);
        room.character_collide_all();
        room.particle_update_all();
        let after = room.mem[jaguar.hits()];
        assert!(after < before);
        let numbers = new_jaguar_numbers(&room, jaguar, &mut previous_numbers);
        assert_eq!(numbers.len(), 2, "two separately spawned arrows both deal damage");
        assert_eq!(numbers.iter().map(|&n| u16::from(n)).sum::<u16>(), u16::from(before-after));
    }

}

#[cfg(test)]
mod persistent_boss_spell_tests {
    use super::*;
    use crate::world::{object::PersistentSpellContacts,test_room::TestRoom};

    fn fixture() -> (TestRoom,Character,Character,Character) {
        let mut room=TestRoom::new();
        room.set_water(WATER_TYPE_WATER,-50.0);
        let a=room.spawn_player([0.0,-20.0],1);
        room.object.global_spawn_class=1;
        let b=room.spawn("CPLAYER",[15.0,-20.0],TEAM_GOOD,0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,b.number());
        room.input.player_device_type=[PLAYER_DEVICE_KEYBOARD,PLAYER_DEVICE_JOYSTICK_1,0,0];
        for h in [a,b] {
            room.mem[h.level()]=10;
            room.mem[h.intelligence()]=50;
            room.mem[h.mana_max()]=20;
            room.mem[h.mana()]=20;
            room.mem.set(h.ai_timer(),60000);
        }
        let boss=room.spawn("CSOVJAG",[0.0,0.0],TEAM_MONSTER,0);
        room.mem.set(boss.ai_timer(),60000);
        room.run(2);
        assert_eq!(room.mem.get(boss.invincible_timer()),0,"native Jaguar deliberately has no hurt immunity");
        (room,a,b,boss)
    }

    fn flame(room:&mut TestRoom,owner:Character,z:f32) {
        room.call_with_floats("PFWALL.EFFECT",&[0,0,owner.number() as i32,250,0,0],&[0.0,0.0,z,1.0]);
    }

    fn cloud(room:&mut TestRoom,owner:Character,z:f32) {
        // Exactly the max legal INT50 Poison Cloud column emitted by PPSNBALL:
        // charge=250, width=7*1.75, amount=13, subspawn=10.
        room.call_with_floats("PDUST.FULLEFFECT",&[13,128,100,100,10,1,owner.number() as i32],&[0.0,0.0,z+0.5,0.50,7.0,0.33]);
    }

    #[test]
    fn persistent_spell_cadence_is_independent_by_caster_target_kind_and_reused_slot() {
        let mut c=PersistentSpellContacts::default();
        assert!(c.allow(1,2,0,100));
        assert!(!c.allow(1,2,0,119));
        assert!(c.allow(1,2,0,120));
        assert!(c.allow(2,1,0,120));
        assert!(c.allow(3,2,0,120));
        assert!(c.allow(1,4,0,120));
        assert!(c.allow(1,2,1,120));
        c.forget_actor(2);
        assert!(c.allow(1,2,0,121));
        assert!(!c.allow(1,4,0,121));
        c.clear();
        assert!(c.allow(1,4,0,121));
        assert!(c.allow(1,2,0,u32::MAX-5));
        assert!(!c.allow(1,2,0,4));
        assert!(c.allow(1,2,0,14));
        assert!(c.allow(1,2,3,100));
        assert!(!c.allow(1,2,3,123));
        assert!(c.allow(3,2,3,123));
        assert!(c.allow(1,4,3,123));
        assert!(c.allow(1,2,3,124));
        c.forget_actor(2);
        assert!(c.allow(1,2,3,125));
    }

    #[test]
    fn persistent_player_flames_do_not_repeat_wounds_each_tick_on_jaguar() {
        let (mut room,a,b,boss)=fixture();
        let pos=room.mem.get(boss.position());
        let original=room.mem[boss.hits()];
        // Two actual source particles from the same local caster overlap.
        flame(&mut room,a,pos[Z]);
        flame(&mut room,a,pos[Z]);
        assert_eq!(room.particles("PFWALL").len(),2);
        let tapped=room.mem[boss.hits_tapped()];
        room.run(1);
        assert_eq!(room.mem[boss.hits_tapped()],tapped+1,"one actual flame wound, not two from overlapping sprites");
        assert!(room.mem[boss.hits()]<=original-2);
        assert_eq!(room.mem.get(boss.invincible_timer()),0);
        // The real first contact enrolls retaliation and resets ai_timer to 1
        // in aggro_from_damage. Hold this stationary collision calibration
        // still, without clearing the aggro, wounds, particles or contact ledger.
        assert!(room.damage.hostile_aggro[boss.number() as usize].is_some());
        room.mem.set(boss.ai_timer(),60000);
        room.run(18);
        let still=room.mem.get(boss.position());
        assert!((still[X]-pos[X]).hypot(still[Y]-pos[Y])<0.25,
            "stationary contact calibration requires the boss to remain over the original flames: {pos:?} -> {still:?}");
        assert_eq!(room.mem[boss.hits_tapped()],tapped+1,"not one wound on each rendering/simulation tick");
        // A second local caster is independent even inside the first window.
        flame(&mut room,b,pos[Z]);
        room.run(1);
        assert_eq!(room.mem[boss.hits_tapped()],tapped+2);
        room.run(1);
        assert_eq!(room.mem[boss.hits_tapped()],tapped+3,"first caster's native periodic contact becomes eligible after 20 ticks");
        assert!(!room.particles("PFWALL").is_empty(),"persistent fields are not destroyed");
        assert_eq!(room.mem.get(boss.invincible_timer()),0);
        assert_eq!((room.mem[a.mana()],room.mem[b.mana()]),(20,20),"collision does not change mana");
    }

    #[test]
    fn persistent_player_poison_column_applies_one_contact_per_caster_without_stacking_every_frame() {
        let (mut room,a,b,boss)=fixture();
        let z=room.mem.get(boss.z());
        let original=room.mem[boss.hits()];
        assert_eq!(room.mem.get(boss.poison_timer()),0);
        cloud(&mut room,a,z);
        cloud(&mut room,a,z);
        room.run(1);
        let first=room.mem[boss.hits()];
        let poison=room.mem.get(boss.poison_timer());
        assert_eq!(original-first,4,"actual max-INT gas damage floor(12.25*.65-2)=5, acid armor1");
        assert!((2400..=2450).contains(&poison),"one native poison application: {poison}");
        room.run(4);
        assert_eq!(room.mem[boss.hits()],first,"no repeated direct gas damage on overlap");
        assert!(room.mem.get(boss.poison_timer())<=poison,"no per-frame incremental poison timer");
        cloud(&mut room,b,z);
        room.run(1);
        assert_eq!(first-room.mem[boss.hits()],4,"independent second caster's real column");
        assert!(room.mem.get(boss.poison_timer())>poison+2000,"second cast gets its independent poison application");
        assert_eq!(room.mem.get(boss.invincible_timer()),0);
    }

    fn meteor_impact(room:&mut TestRoom,owner:Character,victim:Character) {
        let pos=room.mem.get(victim.position());
        let z=pos[Z]+f32::from(room.mem[victim.height()])+1.0;
        room.call_with_floats("PFSTORM.SHOTEFFECT",&[owner.number() as i32,250],&[pos[X],pos[Y],z,0.,0.,-0.8]);
    }

    #[test]
    fn real_firestorm_impacts_limit_only_same_caster_same_boss_and_keep_burning_once() {
        let (mut room,a,b,boss)=fixture();
        let fire=room.file("PFSTORM",SDF_FILE_IS_RUN);
        room.damage.balance_probe=Some(Vec::new());
        for owner in [a,a,b] {meteor_impact(&mut room,owner,boss);}
        assert_eq!(room.particles("PFSTORM").len(),3);
        let mut first_tick=None;
        for _ in 0..20 {
            room.mem.set(boss.ai_timer(),60000);
            room.run(1);
            if room.damage.balance_probe.as_ref().unwrap().iter()
                .any(|e|e.victim==boss.number() && e.source_script==fire) {
                first_tick=Some(room.engine.main_game_frame);
                if room.particles("PFSTORM").is_empty(){break;}
            }
        }
        let first=first_tick.expect("real falling meteors collide");
        let log=room.damage.balance_probe.as_ref().unwrap();
        let hits:Vec<_>=log.iter().filter(|e|e.victim==boss.number() && e.source_script==fire).collect();
        assert_eq!(hits.len(),2,"one full actual hit per independent caster: {hits:?}");
        assert_eq!(hits.iter().filter(|e|e.attacker==a.number()).count(),1);
        assert_eq!(hits.iter().filter(|e|e.attacker==b.number()).count(),1);
        assert!(hits.iter().all(|e|e.requested==3 && e.requested_wound==1 && e.hp_before>e.hp_after));
        assert!(room.particles("PFSTORM").is_empty(),"all three meteors still explode");
        let burning=room.particles("PBURNING").len();
        assert!(burning<=8,"only two accepted hits can create burning");
        while room.engine.main_game_frame-first<24 {
            room.mem.set(boss.ai_timer(),60000);
            room.run(1);
        }
        meteor_impact(&mut room,a,boss);
        for _ in 0..20 {
            room.mem.set(boss.ai_timer(),60000);
            room.run(1);
            if room.particles("PFSTORM").is_empty(){break;}
        }
        let full=room.damage.balance_probe.take().unwrap();
        let hits:Vec<_>=full.iter().filter(|e|e.victim==boss.number() && e.source_script==fire).collect();
        assert_eq!(hits.len(),3,"full native impact resumes after 24 ticks");
        assert_eq!(hits.iter().filter(|e|e.attacker==a.number()).count(),2);
        assert_eq!(room.mem.get(boss.invincible_timer()),0,"never grant global invulnerability");
        assert_eq!((room.mem[a.mana()],room.mem[b.mana()]),(20,20));
    }

    #[test]
    fn firestorm_does_not_limit_distinct_ordinary_targets_or_accept_fake_source() {
        let (mut room,a,_,_)=fixture();
        let targets=[room.spawn("CPORC",[-10.,0.],TEAM_MONSTER,0),
                     room.spawn("CPORC",[10.,0.],TEAM_MONSTER,0)];
        for foe in targets {
            room.mem.set(foe.ai_timer(),60000);
            meteor_impact(&mut room,a,foe);
        }
        assert!(!room.arcane_set(targets[0].number() as i32,26,a.number() as i32),
            "cannot consume a boss impact cooldown outside a genuine PFSTORM collision");
        let fire=room.file("PFSTORM",SDF_FILE_IS_RUN);
        room.damage.balance_probe=Some(Vec::new());
        for _ in 0..20 {
            for foe in targets {room.mem.set(foe.ai_timer(),60000);}
            room.run(1);
        }
        let log=room.damage.balance_probe.take().unwrap();
        for foe in targets {
            assert!(log.iter().any(|e|e.victim==foe.number() && e.source_script==fire
                && e.attacker==a.number() && e.requested==3 && e.requested_wound==1),
                "one caster still hits separate ordinary enemies naturally");
        }
    }

    #[test]
    fn real_piercing_lightning_bolt_hits_jaguar_once_but_two_casters_remain_independent() {
        let (mut room,a,b,boss)=fixture();
        let z=room.mem.get(boss.z())+2.5;
        let initial=room.mem[boss.hits()];
        // Native lightning creates four streams, only one of which collides.
        // Both real primary streams cross the broad native receiving volume.
        for hero in [a,b] {
            room.call_with_floats("PZAPPY.SHOTEFFECT",&[hero.number() as i32,250],&[0.0,-12.0,z,0.0,5.0,0.0]);
        }
        assert_eq!(room.particles("PZAPPY").iter().filter(|p|room.mem.get(p.flags())&PART_CHAR_COLLISION_ON!=0).count(),2);
        room.run(8);
        assert_eq!(initial-room.mem[boss.hits()],16,"two distinct actual bolts each deal 8 once, not each overlapping tick");
        assert_eq!(room.mem.get(boss.invincible_timer()),0);
        // New kind from first player remains immediately eligible, despite
        // both recent lightning contacts. No global boss damage lock.
        flame(&mut room,a,z-2.5);
        let before=room.mem[boss.hits_tapped()];
        room.run(1);
        assert_eq!(room.mem[boss.hits_tapped()],before+1);
    }
}