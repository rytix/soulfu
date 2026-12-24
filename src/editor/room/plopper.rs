// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Makes stairs, fences, ledges and the like along the selected vertices.

use crate::prelude::*;

pub const HARDPLOPPER_FENCE: u8 = 0;
pub const HARDPLOPPER_STAIRS: u8 = 1;
pub const HARDPLOPPER_LEDGE: u8 = 2;
pub const HARDPLOPPER_LEDGE_LOOP: u8 = 3;
pub const HARDPLOPPER_DECAL: u8 = 4;
pub const HARDPLOPPER_PAVEMENT: u8 = 5;
pub const HARDPLOPPER_BORDER: u8 = 6;
pub const HARDPLOPPER_MINE: u8 = 7;

impl Game {
    /// This function plops a hard coded model type o' thing into an SRF file...  Used for making
    /// stairs and fences in the room editor.  A list of control vertices should be selected to
    /// show what path the stair/fence should take.  Control vertices get scooted around to provide
    /// uniform spacing if normalize is set.  Width only works for stairs (64 is default).  Type
    /// 0 means fence, 1 means stairs...
    pub fn room_srf_hardplopper(
        &mut self,
        srf_file: Ptr,
        mut width: u8,
        normalize: u8,
        type_: u8,
        base_vertex_ledge: u8,
        randomize_ledge: u8,
        ledge_height: u8,
    ) {
        let stack = self.mem.enter();
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
        let last_vector_xyz = self.mem.alloca(12); // [f32; 3]
        let temp_xyz = self.mem.alloca(12); // [f32; 3]
        let tex_vertex_xy = self.mem.alloca(40); // [[f32; 2]; 5]
        let mut j: u16;
        let mut final_vector_xyz: [f32; 3] = [0.0; 3];
        let mut right_tex_x: f32;

        if self.room.room_select_num > 1 || type_ == HARDPLOPPER_DECAL {
            let num_original = self.room.room_select_num;
            let num_segment = self.room.room_select_num - 1;

            // Space control vertices well...
            if normalize != 0 {
                for i in 0..num_segment {
                    self.mem.set_f32(
                        vector_xyz,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12)
                            - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                    );
                    self.mem.set_f32(
                        vector_xyz + 4,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12 + 4)
                            - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                    );
                    self.mem.set_f32(vector_xyz + 8, 0.0);
                    let length = self.vector_length(vector_xyz) * 0.5;
                    if length > 0.0 {
                        self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) / length - self.mem.f32(vector_xyz));
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(vector_xyz + 4) / length - self.mem.f32(vector_xyz + 4),
                        );
                        j = i;
                        while j < num_segment {
                            self.mem.set_f32(
                                ROOM_SELECT_XYZ + j as u32 * 12 + 12,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12) + self.mem.f32(vector_xyz),
                            );
                            self.mem.set_f32(
                                ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 4,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 4) + self.mem.f32(vector_xyz + 4),
                            );
                            j += 1;
                        }
                    }
                }
            }

            // Adjust the Z values for stairs...
            if type_ == HARDPLOPPER_STAIRS {
                for i in 0..num_segment {
                    self.mem.set_f32(
                        ROOM_SELECT_XYZ + i as u32 * 12 + 12 + 8,
                        self.mem.f32(ROOM_SELECT_XYZ + 8) + (i as i32 + 1) as f32 * 1.0,
                    );
                }
            }
            for i in 0..num_original {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12 + 8,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.30,
                ); // 0.30f is to offset above floor for cartoon lines...
            }

            // Add new vertices to make up the desired geometry...  Original control vertices should not be modified (should get deleted later)...
            let mut worked = true;
            let mut scaling = width as f32 * 0.01953125;
            let mut i: u16 = 0;
            while i < num_segment {
                self.mem.set_f32(
                    vector_xyz,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12) - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                );
                self.mem.set_f32(
                    vector_xyz + 4,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12 + 4)
                        - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                );
                self.mem.set_f32(vector_xyz + 8, 0.0);
                let mut length = self.vector_length(vector_xyz);
                if length > 0.0 {
                    self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) / length);
                    self.mem.set_f32(vector_xyz + 4, self.mem.f32(vector_xyz + 4) / length);
                    if i == 0 {
                        self.mem.set_f32(last_vector_xyz, self.mem.f32(vector_xyz));
                        self.mem.set_f32(last_vector_xyz + 4, self.mem.f32(vector_xyz + 4));
                        self.mem.set_f32(last_vector_xyz + 8, self.mem.f32(vector_xyz + 8));
                        if type_ == HARDPLOPPER_LEDGE_LOOP {
                            self.mem.set_f32(
                                last_vector_xyz,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                    - self.mem.f32(ROOM_SELECT_XYZ + num_segment as u32 * 12),
                            );
                            self.mem.set_f32(
                                last_vector_xyz + 4,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                                    - self.mem.f32(ROOM_SELECT_XYZ + num_segment as u32 * 12 + 4),
                            );
                            self.mem.set_f32(last_vector_xyz + 8, 0.0);
                            length = self.vector_length(last_vector_xyz);
                            if length > 0.0 {
                                self.mem.set_f32(last_vector_xyz, self.mem.f32(last_vector_xyz) / length);
                                self.mem.set_f32(last_vector_xyz + 4, self.mem.f32(last_vector_xyz + 4) / length);
                            }
                        }
                    }
                    final_vector_xyz[X] = (self.mem.f32(last_vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                    final_vector_xyz[Y] = (self.mem.f32(last_vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                    final_vector_xyz[Z] = 0.0;
                    self.mem.set_f32(last_vector_xyz, self.mem.f32(vector_xyz));
                    self.mem.set_f32(last_vector_xyz + 4, self.mem.f32(vector_xyz + 4));
                    self.mem.set_f32(last_vector_xyz + 8, self.mem.f32(vector_xyz + 8));

                    // Add extra vertices for fence...
                    if type_ == HARDPLOPPER_FENCE {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Setup vectors...
                            self.mem.set_f32(temp_xyz, final_vector_xyz[X] - final_vector_xyz[Y]);
                            self.mem.set_f32(temp_xyz + 4, final_vector_xyz[Y] + final_vector_xyz[X]);
                            self.mem.set_f32(temp_xyz + 8, 0.0);
                            length = self.vector_length(temp_xyz);
                            if length > 0.0 {
                                self.mem.set_f32(temp_xyz, self.mem.f32(temp_xyz) / length);
                                self.mem.set_f32(temp_xyz + 4, self.mem.f32(temp_xyz + 4) / length);
                            }
                            self.mem.set_f32(temp_xyz, self.mem.f32(temp_xyz) * scaling);
                            self.mem.set_f32(temp_xyz + 4, self.mem.f32(temp_xyz + 4) * scaling);

                            if i > 0 {
                                // Three vertices on left side of post for bottom railing
                                self.mem
                                    .set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 1.25);
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz)
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz + 4)
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        - self.mem.f32(temp_xyz + 4)
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz)
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + (self.mem.f32(temp_xyz) - self.mem.f32(temp_xyz + 4)) * 0.5
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                                        + (self.mem.f32(temp_xyz) + self.mem.f32(temp_xyz + 4)) * 0.5
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8) - 0.75,
                                    1,
                                );

                                // Three vertices on left side of post for top railing
                                self.mem.set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 3.5);
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz)
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz + 4)
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        - self.mem.f32(temp_xyz + 4)
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz)
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + (self.mem.f32(temp_xyz) - self.mem.f32(temp_xyz + 4)) * 0.5
                                        - self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                                        + (self.mem.f32(temp_xyz) + self.mem.f32(temp_xyz + 4)) * 0.5
                                        - self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8) - 0.75,
                                    1,
                                );
                            }

                            // Four vertices at bottom of post...
                            self.mem.set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8));
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz + 4),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz + 4),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz + 4),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );

                            // Four vertices at top of post...
                            self.mem.set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 4.0);
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz + 4),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz + 4),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + self.mem.f32(temp_xyz),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + self.mem.f32(temp_xyz + 4),
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz),
                                self.mem.f32(temp_xyz + 8),
                                1,
                            );

                            if i < num_segment {
                                // Three vertices on right side of post for bottom railing
                                self.mem
                                    .set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 1.25);
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz)
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4)
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + self.mem.f32(temp_xyz + 4)
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz)
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + (self.mem.f32(temp_xyz + 4) - self.mem.f32(temp_xyz)) * 0.5
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                                        + (-self.mem.f32(temp_xyz) - self.mem.f32(temp_xyz + 4)) * 0.5
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8) - 0.75,
                                    1,
                                );

                                // Three vertices on right side of post for top railing
                                self.mem.set_f32(temp_xyz + 8, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 3.5);
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz)
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4)
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + self.mem.f32(temp_xyz + 4)
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz)
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                                        + (self.mem.f32(temp_xyz + 4) - self.mem.f32(temp_xyz)) * 0.5
                                        + self.mem.f32(vector_xyz) * 0.22,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                                        + (-self.mem.f32(temp_xyz) - self.mem.f32(temp_xyz + 4)) * 0.5
                                        + self.mem.f32(vector_xyz + 4) * 0.22,
                                    self.mem.f32(temp_xyz + 8) - 0.75,
                                    1,
                                );
                            }

                            // Just in case we're on the last segment...
                            if k > 1 {
                                final_vector_xyz[X] =
                                    (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                final_vector_xyz[Y] = (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                i += 1;
                            }
                        }
                    }

                    // Add extra vertices for stairs...
                    if type_ == HARDPLOPPER_STAIRS {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Two vertices for low end of step...  To sides of control vertices...
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );

                            // Two vertices for top of step...  Don't do for last step...
                            if i < num_segment {
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 1.0,
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 1.0,
                                    1,
                                );
                            }

                            // Also put two vertices at floor level...  Don't do for first step...
                            if i > 0 {
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y],
                                    self.mem.f32(ROOM_SELECT_XYZ + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X],
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y],
                                    self.mem.f32(ROOM_SELECT_XYZ + 8),
                                    1,
                                );
                            }

                            // Just in case we're on the last segment...
                            if k > 1 {
                                final_vector_xyz[X] =
                                    (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                final_vector_xyz[Y] = (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                i += 1;
                            }
                        }
                    }

                    // Add extra vertices for pavement...
                    if type_ == HARDPLOPPER_PAVEMENT {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Expand each vertex into two vertices...
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );

                            // Just in case we're on the last segment...
                            if k > 1 {
                                final_vector_xyz[X] =
                                    (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                final_vector_xyz[Y] = (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                i += 1;
                            }
                        }
                    }

                    // Add extra vertices for mine track...
                    if type_ == HARDPLOPPER_MINE {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Expand each vertex into 10 vertices...
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * -1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * -1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.3,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * -1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * -1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.8,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + -final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + -final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.8,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + -final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + -final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.3,
                                1,
                            );

                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 1.0,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 1.0,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.3,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 1.0,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 1.0,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.8,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.8,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 1.25,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.3,
                                1,
                            );

                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * -1.75,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * -1.75,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.0,
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 1.75,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 1.75,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) + 0.0,
                                1,
                            );

                            // Just in case we're on the last segment...
                            if k > 1 {
                                final_vector_xyz[X] =
                                    (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                final_vector_xyz[Y] = (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                i += 1;
                            }
                        }
                    }

                    // Add extra vertices for border...
                    if type_ == HARDPLOPPER_BORDER {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Expand each vertex into two vertices...
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );
                            worked &= self.room_srf_add_vertex(
                                srf_file,
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y],
                                self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                1,
                            );

                            // Just in case we're on the last segment...
                            if k > 1 {
                                final_vector_xyz[X] =
                                    (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                final_vector_xyz[Y] = (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                i += 1;
                            }
                        }
                    }

                    // Add extra vertices for ledges...
                    if type_ == HARDPLOPPER_LEDGE || type_ == HARDPLOPPER_LEDGE_LOOP {
                        let mut k: u16 = 1;
                        if i as i32 + 1 == num_segment as i32 {
                            // Do an extra time to handle final vertex of chain...
                            k += 1;
                        }
                        for _j in 0..k {
                            // Vertices...
                            if base_vertex_ledge != 0 {
                                // Five vertices...
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - final_vector_xyz[X] * 0.5,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - final_vector_xyz[Y] * 0.5,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                    1,
                                );
                                {
                                    self.mem.set_f32(temp_xyz, 0.0);
                                    self.mem.set_f32(temp_xyz + 4, 0.0);
                                    self.mem.set_f32(temp_xyz + 8, 0.0);
                                    if randomize_ledge != 0 {
                                        let mut temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256 * 0.5;
                                        self.mem.set_f32(temp_xyz, temp * final_vector_xyz[X]);
                                        self.mem.set_f32(temp_xyz + 4, temp * final_vector_xyz[Y]);
                                        temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256;
                                        self.mem.set_f32(temp_xyz + 8, temp - 0.5);
                                    }
                                }
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                                        + 1.0
                                        + self.mem.f32(temp_xyz + 8) * 0.5,
                                    1,
                                );
                                {
                                    self.mem.set_f32(temp_xyz, 0.0);
                                    self.mem.set_f32(temp_xyz + 4, 0.0);
                                    self.mem.set_f32(temp_xyz + 8, 0.0);
                                    if randomize_ledge != 0 {
                                        let mut temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256 * 0.5;
                                        self.mem.set_f32(temp_xyz, temp * final_vector_xyz[X]);
                                        self.mem.set_f32(temp_xyz + 4, temp * final_vector_xyz[Y]);
                                        temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256;
                                        self.mem.set_f32(temp_xyz + 8, temp - 0.5);
                                    }
                                }
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                                        + ledge_height as f32
                                        + self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                                {
                                    self.mem.set_f32(temp_xyz, 0.0);
                                    self.mem.set_f32(temp_xyz + 4, 0.0);
                                    self.mem.set_f32(temp_xyz + 8, 0.0);
                                    if randomize_ledge != 0 {
                                        let mut temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256 * 0.5;
                                        self.mem.set_f32(temp_xyz, temp * final_vector_xyz[X]);
                                        self.mem.set_f32(temp_xyz + 4, temp * final_vector_xyz[Y]);
                                        temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256;
                                        self.mem.set_f32(temp_xyz + 8, temp - 0.5);
                                    }
                                }
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X]
                                        - self.mem.f32(temp_xyz),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y]
                                        - self.mem.f32(temp_xyz + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                                        + ledge_height as f32
                                        + self.mem.f32(temp_xyz + 8),
                                    1,
                                );
                            } else {
                                // Four vertices...
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X] * 0.5,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y] * 0.5,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                    1,
                                );
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                                    1,
                                );
                                {
                                    self.mem.set_f32(temp_xyz, 0.0);
                                    self.mem.set_f32(temp_xyz + 4, 0.0);
                                    self.mem.set_f32(temp_xyz + 8, 0.0);
                                    if randomize_ledge != 0 {
                                        let mut temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256 * 0.5;
                                        self.mem.set_f32(temp_xyz, temp * final_vector_xyz[X]);
                                        self.mem.set_f32(temp_xyz + 4, temp * final_vector_xyz[Y]);
                                        temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256;
                                        self.mem.set_f32(temp_xyz + 8, temp - 0.5);
                                    }
                                }
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - self.mem.f32(temp_xyz),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - self.mem.f32(temp_xyz + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                                        + ledge_height as f32
                                        + self.mem.f32(temp_xyz + 8)
                                        - 1.0,
                                    1,
                                );
                                {
                                    self.mem.set_f32(temp_xyz, 0.0);
                                    self.mem.set_f32(temp_xyz + 4, 0.0);
                                    self.mem.set_f32(temp_xyz + 8, 0.0);
                                    if randomize_ledge != 0 {
                                        let mut temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256 * 0.5;
                                        self.mem.set_f32(temp_xyz, temp * final_vector_xyz[X]);
                                        self.mem.set_f32(temp_xyz + 4, temp * final_vector_xyz[Y]);
                                        temp = self.random_number() as f32;
                                        temp *= ONE_OVER_256;
                                        self.mem.set_f32(temp_xyz + 8, temp - 0.5);
                                    }
                                }
                                worked &= self.room_srf_add_vertex(
                                    srf_file,
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + final_vector_xyz[X]
                                        - self.mem.f32(temp_xyz),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + final_vector_xyz[Y]
                                        - self.mem.f32(temp_xyz + 4),
                                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                                        + ledge_height as f32
                                        + self.mem.f32(temp_xyz + 8)
                                        - 1.0,
                                    1,
                                );
                            }

                            // Just in case we're on the last segment...
                            if k > 1 {
                                if type_ == HARDPLOPPER_LEDGE_LOOP {
                                    self.mem.set_f32(
                                        vector_xyz,
                                        self.mem.f32(ROOM_SELECT_XYZ)
                                            - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12),
                                    );
                                    self.mem.set_f32(
                                        vector_xyz + 4,
                                        self.mem.f32(ROOM_SELECT_XYZ + 4)
                                            - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 12 + 4),
                                    );
                                    self.mem.set_f32(vector_xyz + 8, 0.0);
                                    length = self.vector_length(vector_xyz);
                                    if length > 0.0 {
                                        self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) / length);
                                        self.mem.set_f32(vector_xyz + 4, self.mem.f32(vector_xyz + 4) / length);
                                    }
                                    final_vector_xyz[X] =
                                        (self.mem.f32(last_vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                    final_vector_xyz[Y] =
                                        (self.mem.f32(last_vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                } else {
                                    final_vector_xyz[X] =
                                        (self.mem.f32(vector_xyz + 4) + self.mem.f32(vector_xyz + 4)) * -scaling;
                                    final_vector_xyz[Y] =
                                        (self.mem.f32(vector_xyz) + self.mem.f32(vector_xyz)) * scaling;
                                }
                                i += 1;
                            }
                        }
                    }
                }
                i += 1;
            }

            // Add extra vertices for decal...  Need 4 of 'em...
            if type_ == HARDPLOPPER_DECAL {
                for i in 0..num_original {
                    worked &= self.room_srf_add_vertex(
                        srf_file,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                        1,
                    );
                    worked &= self.room_srf_add_vertex(
                        srf_file,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) - 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                        1,
                    );
                    worked &= self.room_srf_add_vertex(
                        srf_file,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) - 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                        1,
                    );
                    worked &= self.room_srf_add_vertex(
                        srf_file,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) + 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) + 2.0,
                        self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                        1,
                    );
                }
            }

            // Make sure all vertex locations are up to date...
            for i in 0..self.room.room_select_num {
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4),
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) * 256.0) as i32 as i16 as u16,
                );
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 2,
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) * 256.0) as i32 as i16 as u16,
                );
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 4,
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) * 256.0) as i32 as i16 as u16,
                );
            }

            if worked {
                // Add all triangles...
                if type_ == HARDPLOPPER_FENCE {
                    j = num_original; // First vertex (index into selected vertex array) of current segment...

                    for i in 0..num_segment + 1 {
                        //  s+4    s+5     s+12    s+11                s+17    s+18
                        //  s+7    s+6         s+13                        s+19
                        //  s+0    s+1
                        //  s+3    s+2
                        // Post top & bottom triangles...
                        let mut left_x: f32 = 0.8125;
                        let mut right_x: f32 = 0.96875;
                        let mut top_y: f32 = 0.53125;
                        let mut bottom_y: f32 = 0.9375;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 4],
                            self.room.room_select_list[j as usize + 5],
                            self.room.room_select_list[j as usize + 6],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 4],
                            self.room.room_select_list[j as usize + 6],
                            self.room.room_select_list[j as usize + 7],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize],
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 8,
                            tex_vertex_xy,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize],
                            tex_vertex_xy + 24,
                            tex_vertex_xy + 16,
                            tex_vertex_xy,
                        );

                        // Post side triangles
                        left_x = 0.0625;
                        right_x = 0.8125;
                        top_y = 0.53125;
                        bottom_y = 0.9375;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 7],
                            self.room.room_select_list[j as usize + 6],
                            self.room.room_select_list[j as usize + 2],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 7],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 4],
                            self.room.room_select_list[j as usize + 7],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 4],
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 5],
                            self.room.room_select_list[j as usize + 4],
                            self.room.room_select_list[j as usize],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 5],
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 6],
                            self.room.room_select_list[j as usize + 5],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            16,
                            self.room.room_select_list[j as usize + 6],
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize + 2],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Rail triangles...
                        if i < num_segment {
                            // Do bottom railing first, then top railing...
                            self.mem.set_f32(
                                vector_xyz,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 96)
                                    - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 168),
                            );
                            self.mem.set_f32(
                                vector_xyz + 4,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 96 + 4)
                                    - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 168 + 4),
                            );
                            self.mem.set_f32(vector_xyz + 8, 0.0);
                            let length = self.vector_length(vector_xyz);
                            left_x = 0.0;
                            right_x = length * 0.15;
                            top_y = 0.0625;
                            bottom_y = 0.4375;
                            self.mem.set_f32(tex_vertex_xy, left_x);
                            self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                            self.mem.set_f32(tex_vertex_xy + 8, left_x);
                            self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                            self.mem.set_f32(tex_vertex_xy + 16, right_x);
                            self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                            self.mem.set_f32(tex_vertex_xy + 24, right_x);
                            self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);

                            let mut k: u16 = 0;
                            while k < 4 {
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 8 + k as usize],
                                    self.room.room_select_list[j as usize + 9 + k as usize],
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 14 + k as usize],
                                    self.room.room_select_list[j as usize + 15 + k as usize],
                                    self.room.room_select_list[j as usize + 16 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );

                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 8 + k as usize],
                                    self.room.room_select_list[j as usize + 15 + k as usize],
                                    self.room.room_select_list[j as usize + 14 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 8 + k as usize],
                                    self.room.room_select_list[j as usize + 14 + k as usize],
                                    self.room.room_select_list[j as usize + 9 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 24,
                                    tex_vertex_xy,
                                );

                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 15 + k as usize],
                                    self.room.room_select_list[j as usize + 8 + k as usize],
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 15 + k as usize],
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    self.room.room_select_list[j as usize + 16 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 24,
                                    tex_vertex_xy,
                                );

                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 9 + k as usize],
                                    self.room.room_select_list[j as usize + 14 + k as usize],
                                    self.room.room_select_list[j as usize + 16 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    16,
                                    self.room.room_select_list[j as usize + 9 + k as usize],
                                    self.room.room_select_list[j as usize + 16 + k as usize],
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 24,
                                    tex_vertex_xy,
                                );
                                k += 3;
                            }
                        }

                        j += 20;
                    }
                }
                if type_ == HARDPLOPPER_STAIRS {
                    j = num_original; // First vertex (index into selected vertex array) of current segment...
                    let mut left_tex_x: f32 = 4.0;
                    right_tex_x = 0.5;
                    for i in 0..num_segment {
                        // 2    3       s+0     s+1
                        // 0    1
                        // 4?   5?      s+s+0   s+s+5
                        let skip = if i > 0 { 6 } else { 4 };
                        let skipstt = if i > 0 { 4 } else { 0 };
                        let skiplow = if (i as i32) < num_segment as i32 - 1 { 4 } else { 2 };

                        // Riser
                        let mut left_x = (self.rand() & 255) as f32 * ONE_OVER_256;
                        let mut right_x = left_x + scaling * WALL_TEXTURE_SCALE * 4.0;
                        let mut top_y: f32 = 0.0;
                        let mut bottom_y = WALL_TEXTURE_SCALE;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Walkable area of step
                        self.mem.set_f32(tex_vertex_xy + 4, 0.95);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.05);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, 0.05);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.95);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + skip as usize],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 24,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[j as usize + skip as usize],
                            self.room.room_select_list[j as usize + skip as usize + 1],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Right wall side
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32) * 12 + 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32) * 12 + 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 4),
                        );
                        self.mem.set_f32(vector_xyz + 8, 0.0);
                        let mut length = self.vector_length(vector_xyz);
                        left_x = right_tex_x * WALL_TEXTURE_SCALE;
                        right_x = (right_tex_x + length) * WALL_TEXTURE_SCALE;
                        top_y = 1.0 - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 8) * WALL_TEXTURE_SCALE;
                        bottom_y = 1.0
                            - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32 + skiplow as u32) * 12 + 12 + 8)
                                * WALL_TEXTURE_SCALE;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 32, left_x);
                        self.mem.set_f32(
                            tex_vertex_xy + 32 + 4,
                            1.0 - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 8) * WALL_TEXTURE_SCALE,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize + skip as usize + 1],
                            tex_vertex_xy + 32,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize + skip as usize + 1],
                            self.room.room_select_list[j as usize + skip as usize + skiplow as usize + 1],
                            tex_vertex_xy + 32,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        if i > 0 {
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                6,
                                self.room.room_select_list[j as usize + 1],
                                self.room.room_select_list[j as usize + skip as usize + skiplow as usize + 1],
                                self.room.room_select_list[j as usize + 5],
                                tex_vertex_xy + 32,
                                tex_vertex_xy + 24,
                                tex_vertex_xy,
                            );
                        }
                        right_tex_x += length;

                        // Left wall side
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32) * 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32) * 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 4),
                        );
                        self.mem.set_f32(vector_xyz + 8, 0.0);
                        length = self.vector_length(vector_xyz);
                        left_x = (left_tex_x - length) * WALL_TEXTURE_SCALE;
                        right_x = left_tex_x * WALL_TEXTURE_SCALE;
                        top_y = 1.0 - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 8) * WALL_TEXTURE_SCALE;
                        bottom_y = 1.0
                            - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skip as u32 + skiplow as u32) * 12 + 8)
                                * WALL_TEXTURE_SCALE;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 32, right_x);
                        self.mem.set_f32(
                            tex_vertex_xy + 32 + 4,
                            1.0 - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 8) * WALL_TEXTURE_SCALE,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + skip as usize],
                            self.room.room_select_list[j as usize + 2],
                            tex_vertex_xy + 32,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + skip as usize + skiplow as usize],
                            self.room.room_select_list[j as usize + skip as usize],
                            tex_vertex_xy + 32,
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                        );
                        if i > 0 {
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                6,
                                self.room.room_select_list[j as usize],
                                self.room.room_select_list[j as usize + 4],
                                self.room.room_select_list[j as usize + skip as usize + skiplow as usize],
                                tex_vertex_xy + 32,
                                tex_vertex_xy + 24,
                                tex_vertex_xy,
                            );
                        }
                        left_tex_x -= length;

                        // Unseen bottom (for lines)
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize + skipstt as usize],
                            self.room.room_select_list[j as usize + skipstt as usize + 1],
                            self.room.room_select_list[j as usize + skip as usize + skiplow as usize + 1],
                            NULL,
                            NULL,
                            NULL,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            6,
                            self.room.room_select_list[j as usize + skipstt as usize],
                            self.room.room_select_list[j as usize + skip as usize + skiplow as usize + 1],
                            self.room.room_select_list[j as usize + skip as usize + skiplow as usize],
                            NULL,
                            NULL,
                            NULL,
                        );
                        j += skip;
                    }
                }
                if type_ == HARDPLOPPER_LEDGE || type_ == HARDPLOPPER_LEDGE_LOOP {
                    let skiplow = if base_vertex_ledge != 0 { 1 } else { 0 };
                    scaling = WALL_TEXTURE_SCALE;
                    if type_ == HARDPLOPPER_LEDGE_LOOP {
                        // Find the total length of the ledge...
                        j = num_original; // First vertex (index into selected vertex array) of current segment...
                        right_tex_x = 0.0;
                        for i in 0..num_segment + 1 {
                            let mut skip = j + skiplow + 4;
                            if i >= num_segment {
                                skip = num_original;
                            }
                            self.mem.set_f32(
                                vector_xyz,
                                self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 24)
                                    - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skiplow as u32) * 12 + 24),
                            );
                            self.mem.set_f32(
                                vector_xyz + 4,
                                self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 24 + 4)
                                    - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skiplow as u32) * 12 + 24 + 4),
                            );
                            self.mem.set_f32(vector_xyz + 8, 0.0);
                            let length = self.vector_length(vector_xyz);
                            right_tex_x += length;
                            j += skiplow + 4;
                        }
                        // Recompute scaling to ensure a complete wrap of texture coordinates...
                        if right_tex_x > 0.0 {
                            scaling = (right_tex_x * WALL_TEXTURE_SCALE) as i32 as f32;
                            scaling /= right_tex_x;
                        }
                    }
                    j = num_original; // First vertex (index into selected vertex array) of current segment...
                    right_tex_x = 0.0;
                    for i in 0..num_segment + (type_ == HARDPLOPPER_LEDGE_LOOP) as u16 {
                        // Skip takes the place of j (for next set of vertices)...
                        let mut skip = j + skiplow + 4;
                        if i >= num_segment {
                            skip = num_original;
                        }

                        // Ledge cap triangles...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 24)
                                - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skiplow as u32) * 12 + 24),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 24 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + (j as u32 + skiplow as u32) * 12 + 24 + 4),
                        );
                        self.mem.set_f32(vector_xyz + 8, 0.0);
                        let length = self.vector_length(vector_xyz);
                        let right_x = right_tex_x * scaling;
                        let left_x = (right_tex_x + length) * scaling;
                        let mut top_y: f32 = 0.0390625;
                        let mut bottom_y: f32 = 0.9609375;
                        right_tex_x += length;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[skip as usize + skiplow as usize + 2],
                            self.room.room_select_list[skip as usize + skiplow as usize + 3],
                            self.room.room_select_list[j as usize + skiplow as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[skip as usize + skiplow as usize + 2],
                            self.room.room_select_list[j as usize + skiplow as usize + 3],
                            self.room.room_select_list[j as usize + skiplow as usize + 2],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Ledge base triangles...
                        if base_vertex_ledge != 0 {
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                5,
                                self.room.room_select_list[skip as usize + 1],
                                self.room.room_select_list[skip as usize + 2],
                                self.room.room_select_list[j as usize + 2],
                                tex_vertex_xy,
                                tex_vertex_xy + 8,
                                tex_vertex_xy + 16,
                            );
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                5,
                                self.room.room_select_list[skip as usize + 1],
                                self.room.room_select_list[j as usize + 2],
                                self.room.room_select_list[j as usize + 1],
                                tex_vertex_xy,
                                tex_vertex_xy + 16,
                                tex_vertex_xy + 24,
                            );
                        }

                        // Unseen bottom (for lines)
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[skip as usize],
                            self.room.room_select_list[skip as usize + 1],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            5,
                            self.room.room_select_list[skip as usize],
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Ledge wall triangles...
                        top_y = 0.0;
                        bottom_y = (self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 24 + 8)
                            - self.mem.f32(ROOM_SELECT_XYZ + (skip as u32 + skiplow as u32) * 12 + 12 + 8))
                            * WALL_TEXTURE_SCALE;
                        self.mem.set_f32(tex_vertex_xy, left_x);
                        self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                        self.mem.set_f32(tex_vertex_xy + 8, left_x);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 16, right_x);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                        self.mem.set_f32(tex_vertex_xy + 24, right_x);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            4,
                            self.room.room_select_list[skip as usize + skiplow as usize + 1],
                            self.room.room_select_list[skip as usize + skiplow as usize + 2],
                            self.room.room_select_list[j as usize + skiplow as usize + 2],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            4,
                            self.room.room_select_list[skip as usize + skiplow as usize + 1],
                            self.room.room_select_list[j as usize + skiplow as usize + 2],
                            self.room.room_select_list[j as usize + skiplow as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        // Skip to the next set of vertices...
                        j += skiplow + 4;
                    }
                }
                if type_ == HARDPLOPPER_DECAL {
                    width &= 15; // Really decal number...
                    let mut temp = (width & 3) as f32 * 0.25;
                    let left_x = temp + 0.0078125;
                    let right_x = temp + 0.2421875;
                    temp = (width >> 2) as f32 * 0.25;
                    let top_y = temp + 0.0078125;
                    let bottom_y = temp + 0.2421875;
                    self.mem.set_f32(tex_vertex_xy, left_x);
                    self.mem.set_f32(tex_vertex_xy + 4, bottom_y);
                    self.mem.set_f32(tex_vertex_xy + 8, left_x);
                    self.mem.set_f32(tex_vertex_xy + 8 + 4, top_y);
                    self.mem.set_f32(tex_vertex_xy + 16, right_x);
                    self.mem.set_f32(tex_vertex_xy + 16 + 4, top_y);
                    self.mem.set_f32(tex_vertex_xy + 24, right_x);
                    self.mem.set_f32(tex_vertex_xy + 24 + 4, bottom_y);

                    j = num_original;
                    for _i in 0..num_original {
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            29,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 1],
                            self.room.room_select_list[j as usize + 2],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            29,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        j += 4;
                    }
                }
                if type_ == HARDPLOPPER_PAVEMENT {
                    self.mem.set_f32(tex_vertex_xy, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 8, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 16, 1.0);
                    self.mem.set_f32(tex_vertex_xy + 24, 1.0);
                    j = num_original; // First vertex (index into selected vertex array) of current segment...
                    for _i in 0..num_segment {
                        // Reset bottom edges...
                        self.mem.set_f32(tex_vertex_xy + 4, 0.0);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.0);

                        // Left side of road...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 8),
                        );
                        let mut length = self.vector_length(vector_xyz);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, length * WALL_TEXTURE_SCALE * 4.0 + 0.25);
                        self.mem.set_f32(
                            tex_vertex_xy + 8 + 4,
                            (self.mem.f32(tex_vertex_xy + 8 + 4) * 4.0) as i32 as f32 * 0.25,
                        );

                        // Right side of road...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 8),
                        );
                        length = self.vector_length(vector_xyz);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, length * WALL_TEXTURE_SCALE * 4.0 + 0.25);
                        self.mem.set_f32(
                            tex_vertex_xy + 16 + 4,
                            (self.mem.f32(tex_vertex_xy + 16 + 4) * 4.0) as i32 as f32 * 0.25,
                        );

                        // Plop the triangles...
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            17,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            17,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        j += 2;
                    }
                }
                if type_ == HARDPLOPPER_BORDER {
                    let texture = (ledge_height - 2) & 31;
                    self.mem.set_f32(tex_vertex_xy, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 8, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 16, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 24, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 4, 0.0625);
                    self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.0625);
                    self.mem.set_f32(tex_vertex_xy + 16 + 4, 0.9375);
                    self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.9375);
                    j = num_original; // First vertex (index into selected vertex array) of current segment...
                    for _i in 0..num_segment {
                        // Reset edges...
                        self.mem.set_f32(tex_vertex_xy, self.mem.f32(tex_vertex_xy + 8));
                        self.mem.set_f32(tex_vertex_xy + 24, self.mem.f32(tex_vertex_xy + 16));

                        // Left side of border...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 24 + 8),
                        );
                        let mut length = self.vector_length(vector_xyz);
                        self.mem.set_f32(
                            tex_vertex_xy + 8,
                            self.mem.f32(tex_vertex_xy) + length * WALL_TEXTURE_SCALE * 2.0,
                        );

                        // Right side of border...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 12 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 36 + 8),
                        );
                        length = self.vector_length(vector_xyz);
                        self.mem.set_f32(
                            tex_vertex_xy + 16,
                            self.mem.f32(tex_vertex_xy + 24) + length * WALL_TEXTURE_SCALE * 2.0,
                        );

                        // Average 'em together...
                        self.mem.set_f32(
                            tex_vertex_xy + 8,
                            (self.mem.f32(tex_vertex_xy + 8) + self.mem.f32(tex_vertex_xy + 16)) * 0.5,
                        );
                        self.mem.set_f32(tex_vertex_xy + 16, self.mem.f32(tex_vertex_xy + 8));

                        // Plop the triangles...
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            texture,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 2],
                            self.room.room_select_list[j as usize + 3],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            texture,
                            self.room.room_select_list[j as usize],
                            self.room.room_select_list[j as usize + 3],
                            self.room.room_select_list[j as usize + 1],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );
                        j += 2;
                    }
                }
                if type_ == HARDPLOPPER_MINE {
                    self.mem.set_f32(tex_vertex_xy, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 8, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 16, 0.0);
                    self.mem.set_f32(tex_vertex_xy + 24, 0.0);
                    j = num_original; // First vertex (index into selected vertex array) of current segment...
                    for i in 0..num_segment {
                        // Reset edges...
                        self.mem.set_f32(tex_vertex_xy, self.mem.f32(tex_vertex_xy + 8));
                        self.mem.set_f32(tex_vertex_xy + 24, self.mem.f32(tex_vertex_xy + 16));

                        // Left side of border...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 96)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 216),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 96 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 216 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 96 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 216 + 8),
                        );
                        let mut length = self.vector_length(vector_xyz);
                        self.mem.set_f32(
                            tex_vertex_xy + 8,
                            self.mem.f32(tex_vertex_xy) + length * WALL_TEXTURE_SCALE * 2.0,
                        );

                        // Right side of border...
                        self.mem.set_f32(
                            vector_xyz,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 108)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 228),
                        );
                        self.mem.set_f32(
                            vector_xyz + 4,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 108 + 4)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 228 + 4),
                        );
                        self.mem.set_f32(
                            vector_xyz + 8,
                            self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 108 + 8)
                                - self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 228 + 8),
                        );
                        length = self.vector_length(vector_xyz);
                        self.mem.set_f32(
                            tex_vertex_xy + 16,
                            self.mem.f32(tex_vertex_xy + 24) + length * WALL_TEXTURE_SCALE * 2.0,
                        );

                        // Average 'em together...
                        self.mem.set_f32(
                            tex_vertex_xy + 8,
                            (self.mem.f32(tex_vertex_xy + 8) + self.mem.f32(tex_vertex_xy + 16)) * 0.5,
                        );
                        self.mem.set_f32(tex_vertex_xy + 16, self.mem.f32(tex_vertex_xy + 8));

                        // Plop rail triangles...
                        self.mem.set_f32(tex_vertex_xy, self.mem.f32(tex_vertex_xy) * 0.25);
                        self.mem.set_f32(tex_vertex_xy + 8, self.mem.f32(tex_vertex_xy + 8) * 0.25);
                        self.mem.set_f32(tex_vertex_xy + 16, self.mem.f32(tex_vertex_xy + 16) * 0.25);
                        self.mem.set_f32(tex_vertex_xy + 24, self.mem.f32(tex_vertex_xy + 24) * 0.25);
                        let mut k: u16 = 0;
                        while k < 5 {
                            // Left side
                            self.mem.set_f32(tex_vertex_xy + 4, 0.00);
                            self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.00);
                            self.mem.set_f32(tex_vertex_xy + 16 + 4, 0.25);
                            self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.25);
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[(j as usize) + k as usize],
                                self.room.room_select_list[j as usize + 10 + k as usize],
                                self.room.room_select_list[j as usize + 11 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 8,
                                tex_vertex_xy + 16,
                            );
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[(j as usize) + k as usize],
                                self.room.room_select_list[j as usize + 11 + k as usize],
                                self.room.room_select_list[j as usize + 1 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 16,
                                tex_vertex_xy + 24,
                            );

                            // Top side
                            self.mem.set_f32(tex_vertex_xy + 4, 0.25);
                            self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.25);
                            self.mem.set_f32(tex_vertex_xy + 16 + 4, 0.50);
                            self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.50);
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 1 + k as usize],
                                self.room.room_select_list[j as usize + 11 + k as usize],
                                self.room.room_select_list[j as usize + 12 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 8,
                                tex_vertex_xy + 16,
                            );
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 1 + k as usize],
                                self.room.room_select_list[j as usize + 12 + k as usize],
                                self.room.room_select_list[j as usize + 2 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 16,
                                tex_vertex_xy + 24,
                            );

                            // Right side
                            self.mem.set_f32(tex_vertex_xy + 4, 0.50);
                            self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.50);
                            self.mem.set_f32(tex_vertex_xy + 16 + 4, 0.75);
                            self.mem.set_f32(tex_vertex_xy + 24 + 4, 0.75);
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 2 + k as usize],
                                self.room.room_select_list[j as usize + 12 + k as usize],
                                self.room.room_select_list[j as usize + 13 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 8,
                                tex_vertex_xy + 16,
                            );
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 2 + k as usize],
                                self.room.room_select_list[j as usize + 13 + k as usize],
                                self.room.room_select_list[j as usize + 3 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 16,
                                tex_vertex_xy + 24,
                            );

                            // Under side
                            self.mem.set_f32(tex_vertex_xy + 4, 0.75);
                            self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.75);
                            self.mem.set_f32(tex_vertex_xy + 16 + 4, 1.00);
                            self.mem.set_f32(tex_vertex_xy + 24 + 4, 1.00);
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 3 + k as usize],
                                self.room.room_select_list[j as usize + 13 + k as usize],
                                self.room.room_select_list[j as usize + 10 + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 8,
                                tex_vertex_xy + 16,
                            );
                            self.room_srf_add_texture_triangle(
                                srf_file,
                                14,
                                self.room.room_select_list[j as usize + 3 + k as usize],
                                self.room.room_select_list[j as usize + 10 + k as usize],
                                self.room.room_select_list[(j as usize) + k as usize],
                                tex_vertex_xy,
                                tex_vertex_xy + 16,
                                tex_vertex_xy + 24,
                            );

                            // Plop starting segment endcaps...
                            if i == 0 {
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    14,
                                    self.room.room_select_list[(j as usize) + k as usize],
                                    self.room.room_select_list[j as usize + 1 + k as usize],
                                    self.room.room_select_list[j as usize + 2 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    14,
                                    self.room.room_select_list[(j as usize) + k as usize],
                                    self.room.room_select_list[j as usize + 2 + k as usize],
                                    self.room.room_select_list[j as usize + 3 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );
                            }

                            // Plop ending segment endcaps...
                            if i as i32 == num_segment as i32 - 1 {
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    14,
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    self.room.room_select_list[j as usize + 13 + k as usize],
                                    self.room.room_select_list[j as usize + 12 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 8,
                                    tex_vertex_xy + 16,
                                );
                                self.room_srf_add_texture_triangle(
                                    srf_file,
                                    14,
                                    self.room.room_select_list[j as usize + 10 + k as usize],
                                    self.room.room_select_list[j as usize + 12 + k as usize],
                                    self.room.room_select_list[j as usize + 11 + k as usize],
                                    tex_vertex_xy,
                                    tex_vertex_xy + 16,
                                    tex_vertex_xy + 24,
                                );
                            }

                            k += 4;
                        }
                        self.mem.set_f32(tex_vertex_xy, self.mem.f32(tex_vertex_xy) * 4.00);
                        self.mem.set_f32(tex_vertex_xy + 8, self.mem.f32(tex_vertex_xy + 8) * 4.00);
                        self.mem.set_f32(tex_vertex_xy + 16, self.mem.f32(tex_vertex_xy + 16) * 4.00);
                        self.mem.set_f32(tex_vertex_xy + 24, self.mem.f32(tex_vertex_xy + 24) * 4.00);

                        // Plop wooden tie triangles
                        self.mem.set_f32(tex_vertex_xy + 4, 0.00);
                        self.mem.set_f32(tex_vertex_xy + 8 + 4, 0.00);
                        self.mem.set_f32(tex_vertex_xy + 16 + 4, 1.00);
                        self.mem.set_f32(tex_vertex_xy + 24 + 4, 1.00);
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            15,
                            self.room.room_select_list[j as usize + 8],
                            self.room.room_select_list[j as usize + 18],
                            self.room.room_select_list[j as usize + 19],
                            tex_vertex_xy,
                            tex_vertex_xy + 8,
                            tex_vertex_xy + 16,
                        );
                        self.room_srf_add_texture_triangle(
                            srf_file,
                            15,
                            self.room.room_select_list[j as usize + 8],
                            self.room.room_select_list[j as usize + 19],
                            self.room.room_select_list[j as usize + 9],
                            tex_vertex_xy,
                            tex_vertex_xy + 16,
                            tex_vertex_xy + 24,
                        );

                        j += 10;
                    }
                }
            }

            // Delete all control vertices...
            self.room.room_select_num = num_original;
            i = 50000;
            while i > 0 {
                i -= 1;
                if self.room_select_inlist(i) {
                    self.room_srf_delete_vertex(srf_file, i);
                }
            }
            self.room.room_select_num = 0;
            self.room_srf_autotexture(srf_file);
        }
        self.mem.leave(stack);
    }
}
