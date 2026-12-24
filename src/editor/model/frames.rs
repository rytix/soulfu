// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Animation frames of a model, with the base models and shadows that they use.

use crate::prelude::*;

impl Game {
    /// This function changes the base model for a given frame, and replaces bone/joint locations
    /// with values from the Boning Model frame.  If new_base_model is 65535, the function returns
    /// the current base_model for the given frame.  Otherwise, it returns TRUE if the frame
    /// changed okay, or FALSE if there was a problem.
    pub fn render_change_frame_base_model(&mut self, mut data: Ptr, frame: u16, new_base_model: u16) -> u16 {
        let stack = self.mem.enter();
        let base_model_data_start = self.mem.alloca(4); // Ptr
        let data_start = data;

        // Go to the current base model, and determine its size
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        self.mem.set_u32(base_model_data_start, data);
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let mut frame_data: Ptr;
        if new_base_model == 65535 {
            // Return the base model for the specified frame...
            frame_data = self.mem.u32(frame_data_start + frame as u32 * 4);
            let result = self.mem[frame_data + 2] as u16;
            self.mem.leave(stack);
            return result;
        }
        if new_base_model >= num_base_model as u16 {
            self.mem.leave(stack);
            return 0;
        }

        // Need to change the base model for the given frame...
        // Start by finding the first frame that uses the desired base model...  Quit if there isn't one...
        let mut j = num_bone_frame;
        let mut i: u16 = 0;
        while i < num_bone_frame {
            frame_data = self.mem.u32(frame_data_start + i as u32 * 4);
            if self.mem[frame_data + 2] as u16 == new_base_model {
                j = i;
                i = num_bone_frame;
            }
            i += 1;
        }
        if j == num_bone_frame {
            self.mem.leave(stack);
            return 0; // Not found...
        }
        let copy_from_frame = j;

        // Determine the size of the current frame...
        frame_data = self.mem.u32(frame_data_start + frame as u32 * 4);
        let mut base_model = self.mem[frame_data + 2];
        let mut base_model_data =
            self.rdy_read_ptr(self.mem.u32(base_model_data_start) + base_model as u32 * 5 * 4, data_start);
        let mut num_joint = self.mem.u16(base_model_data + 4);
        let mut num_bone = self.mem.u16(base_model_data + 6);
        let mut size = 11 + 24 * num_bone as i32 + 12 * num_joint as i32;
        frame_data += size as u32;
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            let alpha = self.mem[frame_data];
            frame_data += 1;
            size += 1;
            if alpha != 0 {
                size += 32;
                frame_data += 32;
            }
        }
        frame_data -= size as u32;
        let new_frame_data = frame_data;

        // Determine the size of the desired base model frame...
        frame_data = self.mem.u32(frame_data_start + copy_from_frame as u32 * 4);
        base_model = self.mem[frame_data + 2];
        base_model_data =
            self.rdy_read_ptr(self.mem.u32(base_model_data_start) + base_model as u32 * 5 * 4, data_start);
        num_joint = self.mem.u16(base_model_data + 4);
        num_bone = self.mem.u16(base_model_data + 6);
        let mut copy_from_size = 11 + 24 * num_bone as i32 + 12 * num_joint as i32;
        frame_data += copy_from_size as u32;
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            let alpha = self.mem[frame_data];
            frame_data += 1;
            copy_from_size += 1;
            if alpha != 0 {
                copy_from_size += 32;
                frame_data += 32;
            }
        }
        frame_data -= size as u32;

        // Delete the current frame, and move the desired one into its spot...
        self.mem.copy(self.common.mainbuffer, frame_data, copy_from_size as u32);
        if self.sdf_insert_data(new_frame_data, NULL, -size) {
            self.sdf_insert_data(new_frame_data, self.common.mainbuffer, copy_from_size);
            // Change the pointers to all of the later frames to be correct...
            size = copy_from_size - size; // Amount to push 'em back...
            i = frame + 1;
            while i < num_bone_frame {
                self.mem.set_u32(
                    frame_data_start + i as u32 * 4,
                    self.mem.u32(frame_data_start + i as u32 * 4) + size as u32,
                );
                i += 1;
            }
            self.mem.leave(stack);
            return 1;
        }
        self.mem.leave(stack);
        0
    }

    /// This function adds a new base model to a given file.  New one is a copy of the given
    /// one.  If insert mode is FALSE, the given base_model is deleted instead (frame is really
    /// base model in this case...)
    pub fn render_insert_base_model(&mut self, mut data: Ptr, frame: u16, insert_mode: u8) -> bool {
        let data_start = data;

        // Go to the current base model, and determine its size
        let start_data = data;
        data += 2;
        data += 1;
        let mut num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if insert_mode != 0 && frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        let mut base_model_data_start = data;
        let mut frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let mut frame_data: Ptr;

        let base_model: u16 = if insert_mode != 0 {
            frame_data = self.mem.u32(frame_data_start + frame as u32 * 4);
            self.mem[frame_data + 2] as u16
        } else {
            frame
        };
        if base_model >= num_base_model as u16 {
            return false;
        }
        let detail_level: u8 = 0;
        let mut base_model_data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data = base_model_data;
        let bone_data = self.rdy_read_ptr(base_model_data + 16, data_start);
        base_model_data = self.rdy_read_ptr(base_model_data, data_start);
        let num_bone = self.mem.u16(base_model_data + 6);
        let mut size = (bone_data - base_model_data) as i32;
        size += num_bone as i32 * 9;
        let num_line = self.mem.u16(base_model_data + size as u32);
        size += num_line as i32 * 8 + 2;

        // Which mode are we in?
        if insert_mode != 0 {
            // Try to copy the data...
            if num_base_model == 255 {
                return false;
            }
            if self.sdf_insert_data(base_model_data + size as u32, base_model_data, size) {
                // Increase the number of base models...
                num_base_model += 1;
                self.mem[start_data + 3] = num_base_model;

                // Now insert a new pointer block in the base model stuff...
                self.sdf_insert_data(data + 20, data, 20);

                // Okay, now update all of the base model pointers
                for i in 0..num_base_model as u16 {
                    if i > base_model {
                        self.mem
                            .set_u32(base_model_data_start, self.mem.u32(base_model_data_start) + (size as u32 + 20));
                        self.mem.set_u32(
                            base_model_data_start + 4,
                            self.mem.u32(base_model_data_start + 4) + (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 8,
                            self.mem.u32(base_model_data_start + 8) + (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 12,
                            self.mem.u32(base_model_data_start + 12) + (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 16,
                            self.mem.u32(base_model_data_start + 16) + (size as u32 + 20),
                        );
                    } else {
                        self.mem.set_u32(base_model_data_start, self.mem.u32(base_model_data_start) + 20);
                        self.mem.set_u32(base_model_data_start + 4, self.mem.u32(base_model_data_start + 4) + 20);
                        self.mem.set_u32(base_model_data_start + 8, self.mem.u32(base_model_data_start + 8) + 20);
                        self.mem.set_u32(base_model_data_start + 12, self.mem.u32(base_model_data_start + 12) + 20);
                        self.mem.set_u32(base_model_data_start + 16, self.mem.u32(base_model_data_start + 16) + 20);
                    }
                    base_model_data_start += 20;
                }
                frame_data_start += BASE_MODEL_ENTRY_SIZE;

                // Now update all of the frame pointers, update base model references while we're at it...
                for i in 0..num_bone_frame {
                    self.mem.set_u32(
                        frame_data_start + i as u32 * 4,
                        self.mem.u32(frame_data_start + i as u32 * 4) + (size as u32 + 20),
                    );
                    frame_data = self.mem.u32(frame_data_start + i as u32 * 4);
                    if self.mem[frame_data + 2] as u16 > base_model {
                        self.mem[frame_data + 2] += 1;
                    }
                }

                // Now change the base model of the current frame to be the new base model...
                frame_data = self.mem.u32(frame_data_start + frame as u32 * 4);
                self.mem[frame_data + 2] += 1;
                return true;
            }
        } else {
            // Make sure the base model isn't being used
            for i in 0..num_bone_frame {
                frame_data = self.mem.u32(frame_data_start + i as u32 * 4);
                if self.mem[frame_data + 2] as u16 == base_model {
                    return false;
                }
            }

            // Try to delete the data...
            if num_base_model == 1 {
                return false;
            }
            if self.sdf_insert_data(base_model_data, NULL, -size) {
                // Decrease the number of base models...
                num_base_model -= 1;
                self.mem[start_data + 3] = num_base_model;

                // Now get rid of the pointer block in the base model stuff...
                self.sdf_insert_data(data, NULL, -20);

                // Okay, now update all of the base model pointers
                for i in 0..num_base_model as u16 {
                    if i >= base_model {
                        self.mem
                            .set_u32(base_model_data_start, self.mem.u32(base_model_data_start) - (size as u32 + 20));
                        self.mem.set_u32(
                            base_model_data_start + 4,
                            self.mem.u32(base_model_data_start + 4) - (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 8,
                            self.mem.u32(base_model_data_start + 8) - (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 12,
                            self.mem.u32(base_model_data_start + 12) - (size as u32 + 20),
                        );
                        self.mem.set_u32(
                            base_model_data_start + 16,
                            self.mem.u32(base_model_data_start + 16) - (size as u32 + 20),
                        );
                    } else {
                        self.mem.set_u32(base_model_data_start, self.mem.u32(base_model_data_start) - 20);
                        self.mem.set_u32(base_model_data_start + 4, self.mem.u32(base_model_data_start + 4) - 20);
                        self.mem.set_u32(base_model_data_start + 8, self.mem.u32(base_model_data_start + 8) - 20);
                        self.mem.set_u32(base_model_data_start + 12, self.mem.u32(base_model_data_start + 12) - 20);
                        self.mem.set_u32(base_model_data_start + 16, self.mem.u32(base_model_data_start + 16) - 20);
                    }
                    base_model_data_start += 20;
                }
                frame_data_start -= BASE_MODEL_ENTRY_SIZE;

                // Now update all of the frame pointers, update base model references while we're at it...
                for i in 0..num_bone_frame {
                    self.mem.set_u32(
                        frame_data_start + i as u32 * 4,
                        self.mem.u32(frame_data_start + i as u32 * 4) - (size as u32 + 20),
                    );
                    frame_data = self.mem.u32(frame_data_start + i as u32 * 4);
                    if self.mem[frame_data + 2] as u16 > base_model {
                        self.mem[frame_data + 2] -= 1;
                    }
                }
                return true;
            }
        }
        false
    }

    /// This function returns a pointer to the frame's pointer...  Blarg...
    pub fn get_frame_pointer(&self, mut data: Ptr, frame: u16) -> Ptr {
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
        frame_data += frame as u32 * BONE_FRAME_ENTRY_SIZE;
        frame_data
    }

    /// This function returns a pointer to the start of a frame's shadow data...
    pub fn get_start_of_frame_shadows(&mut self, mut data: Ptr, frame: u16) -> Ptr {
        let data_start = data;

        data += 3;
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
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let num_joint = self.mem.u16(data);
        data += 2;
        let num_bone = self.mem.u16(data);
        frame_data += 11 + 24 * num_bone as u32 + 12 * num_joint as u32;
        frame_data
    }

    /// Sets how dark each of the 4 shadows of a frame is, with 4 bits for each one.  The ones that are
    /// turned on get their corners, and the ones that are turned off lose them.
    pub fn model_set_shadow_alpha(&mut self, file: Ptr, frame: u16, alphas: i32) {
        let mut data = self.get_start_of_frame_shadows(file, frame);
        if data == NULL {
            return;
        }
        let mut bytes_added = 0;
        for shadow in 0..4 {
            let was_on = self.mem[data] != 0;
            let alpha = ((alphas >> (shadow << 2) & 15) << 4) as u8; // 0 to 240
            self.mem[data] = alpha;
            data += 1;
            match (was_on, alpha != 0) {
                (true, true) => data += 32, // Just modifying opacity...
                (true, false) => {
                    // Turning it off...
                    self.sdf_insert_data(data, NULL, -32);
                    self.render.select_num = 0;
                    bytes_added -= 32;
                }
                (false, true) => {
                    // Turning it on...
                    self.sdf_insert_data(data, NULL, 32);
                    self.render.select_num = 0;
                    for (i, value) in [-1.3, -1.3, 1.3, -1.3, 1.3, 1.3, -1.3, 1.3].into_iter().enumerate() {
                        self.mem.set_f32(data + i as u32 * 4, value);
                    }
                    for corner in 0..4 {
                        self.select_add((shadow << 4) + corner, data + corner as u32 * 8);
                    }
                    data += 32;
                    bytes_added += 32;
                }
                (false, false) => {}
            }
        }

        // Push around later bone frames...
        if bytes_added != 0 {
            let mut frame = frame + 1;
            let mut pointer = self.get_frame_pointer(file, frame);
            while pointer != NULL {
                self.mem.set_u32(pointer, self.mem.u32(pointer) + bytes_added as u32);
                frame += 1;
                pointer = self.get_frame_pointer(file, frame);
            }
        }
    }

    /// This function inserts a copy of the given frame directly after the original.  Deletes
    /// the given frame if insert_mode is FALSE.  Returns TRUE if it worked, FALSE if not.
    pub fn render_insert_frame(&mut self, mut data: Ptr, mut frame: u16, insert_mode: u8) -> bool {
        let data_start = data;

        let start_data = data;
        let flags = self.mem.u16(data);
        data += 2;
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            return false;
        }
        let num_detail_level = self.mem[data];
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let mut num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let base_model_data_start = data;

        // Go to the current base model
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
        let mut frame_data = self.mem.u32(frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);

        // Determine data size...   Need to count shadows...
        let mut size = 11 + 24 * num_bone + 12 * num_joint;
        frame_data += size as u32;
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            let alpha = self.mem[frame_data];
            frame_data += 1;
            size += 1;
            if alpha != 0 {
                size += 32;
                frame_data += 32;
            }
        }

        if insert_mode != 0 {
            log!("INFO:   Frame insert, {} to {}", frame, frame as i32 + 1);
            log!("INFO:     Frame {} is {} bytes", frame, size);

            // Insert a frame...  Copy current one...
            if self.sdf_insert_data(frame_data, frame_data - size as u32, size as i32) {
                log!("INFO:     Inserted data");
                // Update number of frames for this base model
                let new_frame_data = frame_data;
                num_bone_frame += 1;
                self.mem.set_u16(start_data + 4, num_bone_frame);
                log!("INFO:     Num_bone_frame updated");

                // Update bone frame pointers...
                frame += 1;
                frame_data = frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE;
                if self.sdf_insert_data(frame_data, NULL, BONE_FRAME_ENTRY_SIZE as i32) {
                    log!("INFO:     Added bone frame pointer for frame {}", frame);
                    self.mem.set_u32(frame_data, new_frame_data);
                    frame_data += BONE_FRAME_ENTRY_SIZE;
                    frame += 1;
                    while frame < num_bone_frame {
                        log!("INFO:     Pushed back pointer for frame {} by size", frame);
                        self.mem.set_u32(frame_data, self.mem.u32(frame_data) + size as u32);
                        frame_data += BONE_FRAME_ENTRY_SIZE;
                        frame += 1;
                    }

                    // Update every every base model pointer to account for
                    // scoochin' 'em back with last insert...
                    base_model_data = base_model_data_start;
                    for i in 0..num_detail_level as u16 {
                        for j in 0..num_base_model as u16 {
                            log!("INFO:     Pushed base {}, Detail {}, back by BONE_FRAME_ENTRY_SIZE", j, i);
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) + BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) + BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) + BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) + BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) + BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                        }
                    }

                    // Update every bone frame pointer to account for
                    // scoochin' 'em back with last insert...
                    frame_data = frame_data_start;
                    for frame in 0..num_bone_frame {
                        log!("INFO:     Pushed back frame {} by BONE_FRAME_ENTRY_SIZE", frame);
                        self.mem.set_u32(frame_data, self.mem.u32(frame_data) + BONE_FRAME_ENTRY_SIZE);
                        frame_data += BONE_FRAME_ENTRY_SIZE;
                    }

                    return true;
                }
            }
        } else {
            // Delete the frame
            if num_bone_frame < 2 {
                return false;
            }
            frame_data -= size as u32;
            if self.sdf_insert_data(frame_data, NULL, -(size as i32)) {
                // Update number of joints for this base model
                num_bone_frame -= 1;
                self.mem.set_u16(start_data + 4, num_bone_frame);

                // Update bone frame pointers...
                frame_data = frame_data_start + frame as u32 * BONE_FRAME_ENTRY_SIZE;
                if self.sdf_insert_data(frame_data, NULL, -(BONE_FRAME_ENTRY_SIZE as i32)) {
                    while frame < num_bone_frame {
                        self.mem.set_u32(frame_data, self.mem.u32(frame_data) - size as u32);
                        frame_data += BONE_FRAME_ENTRY_SIZE;
                        frame += 1;
                    }

                    // Update every every base model pointer to account for
                    // scoochin' 'em forward with last insert...
                    base_model_data = base_model_data_start;
                    for _i in 0..num_detail_level as u16 {
                        for _j in 0..num_base_model as u16 {
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) - BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) - BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) - BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) - BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                            self.mem.set_u32(base_model_data, self.mem.u32(base_model_data) - BONE_FRAME_ENTRY_SIZE);
                            base_model_data += 4;
                        }
                    }

                    // Update every bone frame pointer to account for
                    // scoochin' 'em forward with last insert...
                    frame_data = frame_data_start;
                    for _frame in 0..num_bone_frame {
                        self.mem.set_u32(frame_data, self.mem.u32(frame_data) - BONE_FRAME_ENTRY_SIZE);
                        frame_data += BONE_FRAME_ENTRY_SIZE;
                    }

                    return true;
                }
            }
        }
        false
    }

    /// If link_data is given, this function links one RDY (data) file to the animations
    /// of another RDY file (link_data).  If link_data is NULL, the function returns the
    /// name of the RDY file used for animation frames, or the string "NO LINK".
    /// In order to link, the two files must have the same number of base models.  The link
    /// file must have an equal or greater number of bones and joints for each base model.
    /// The joints and bones should also be in the same order, so the animation doesn't get
    /// all weird, but that isn't checked...  If setting linkage doesn't work, it returns
    /// NULL.  Non-NULL means that it worked...  If link_data is the same as data, the file
    /// should be unlinked, though an export is necessary to save the frames...
    pub fn render_get_set_external_linkage(&mut self, mut data: Ptr, mut link_data: Ptr) -> Ptr {
        // Read the header...
        let start_data = data;
        let mut flags = self.mem.u16(data);
        data += 2;
        let num_detail_level = self.mem[data];
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut base_model_data_start = data;
        let frame_data_start = data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;

        if link_data != NULL {
            if link_data == start_data {
                // Just unflag it...
                flags &= 0xFFFF - DDD_EXTERNAL_BONE_FRAMES;
                self.mem.set_u16(start_data, flags);
            } else {
                // Read the link file's header...
                let link_data_start = link_data;
                link_data += 3;
                if num_base_model != self.mem[link_data] {
                    return NULL;
                }
                link_data += 1;
                let link_num_bone_frame = self.mem.u16(link_data);
                link_data += 2;
                link_data += 256;
                link_data += MAX_DDD_SHADOW_TEXTURE;
                let link_base_model_data_start = link_data;
                let link_frame_data_start = link_data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;

                // Trying to set linkage...  Check to make sure it won't explode everything...
                for i in 0..num_base_model as u16 {
                    // Read in number of bones and joints
                    let mut base_model_data = start_data + self.mem.u32(base_model_data_start + i as u32 * 5 * 4);
                    let num_joint = self.mem.u16(base_model_data + 4);
                    let num_bone = self.mem.u16(base_model_data + 6);
                    base_model_data = link_data_start + self.mem.u32(link_base_model_data_start + i as u32 * 5 * 4);
                    let link_num_joint = self.mem.u16(base_model_data + 4);
                    let link_num_bone = self.mem.u16(base_model_data + 6);
                    if num_bone > link_num_bone {
                        return NULL;
                    }
                    if num_joint > link_num_joint {
                        return NULL;
                    }
                }

                // Okay, it shouldn't blow up...  Set the flag...
                flags |= DDD_EXTERNAL_BONE_FRAMES;
                self.mem.set_u16(start_data, flags);

                // Copy the frame pointer block from the linked file...  Destroy old frame pointers...
                self.sdf_insert_data(frame_data_start, NULL, -(num_bone_frame as i32 * BONE_FRAME_ENTRY_SIZE as i32));
                self.sdf_insert_data(
                    frame_data_start,
                    link_frame_data_start,
                    link_num_bone_frame as i32 * BONE_FRAME_ENTRY_SIZE as i32,
                );

                // Write the number of frames
                self.mem.set_u16(start_data + 4, link_num_bone_frame);

                // Push back/forward the base model pointers to make up for adding/deleting frames
                let mut push_back = link_num_bone_frame as i32;
                push_back -= num_bone_frame as i32;
                push_back *= BONE_FRAME_ENTRY_SIZE as i32;
                for _i in 0..num_detail_level as u16 {
                    for _j in 0..num_base_model as u16 {
                        for _k in 0..5u16 {
                            self.mem
                                .set_u32(base_model_data_start, self.mem.u32(base_model_data_start) + push_back as u32);
                            base_model_data_start += 4;
                        }
                    }
                }
            }
            // Return non-NULL to show that it worked...
            1
        } else {
            // Trying to see if it's linked or not...  Check the flag...
            if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                return NO_LINK;
            }
            if num_bone_frame == 0 {
                return NO_LINK;
            }

            // Looks like it is linked, search through all files to find the filename...
            let first_frame_data = self.mem.u32(frame_data_start);
            for i in 0..self.datafile.sdf_num_files as u16 {
                let index = self.datafile.sdf_index + ((i as u32) << 4);

                // Only check RDY files...
                let file_type = self.mem[index + 4] & 15;
                if file_type == SDF_FILE_IS_RDY {
                    // See if the first frame is in the current file's data block...
                    let file_start = self.sdf_index_get_data(index);
                    let file_size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
                    if first_frame_data >= file_start && first_frame_data < file_start + file_size {
                        // Found a match...
                        self.sdf_get_filename(i as i32, LINKAGE_FILENAME);
                        return LINKAGE_FILENAME;
                    }
                }
            }

            // Didn't find a match...
            NO_LINK
        }
    }

    /// This function centers the joints of a model on the given axis...
    pub fn render_center_frame(&mut self, mut data: Ptr, frame: u16, mut axis: u8) {
        let data_start = data;

        let start_data = data;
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

        // Go to the current base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 4;
        let num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        frame_data += 11;

        // Find the min and max on the given axis...
        frame_data += num_bone as u32 * 24; // Skip bones...
        let mut joint_data = frame_data;
        let joint_data_start = joint_data;
        let mut min: f32 = 10000.0;
        let mut max: f32 = -10000.0;
        for _i in 0..num_joint {
            if self.mem.f32(joint_data + axis as u32 * 4) < min {
                min = self.mem.f32(joint_data + axis as u32 * 4);
            }
            if self.mem.f32(joint_data + axis as u32 * 4) > max {
                max = self.mem.f32(joint_data + axis as u32 * 4);
            }
            joint_data += 12;
        }

        // Scooch the joints around...
        joint_data = joint_data_start;
        let mut offset = (max - min) * 0.5 - max;

        if axis == Z as u8 {
            offset = -0.25;
        }
        if axis == 3 {
            offset = 0.25;
            axis = Z as u8;
        }

        for _i in 0..num_joint {
            self.mem.set_f32(joint_data + axis as u32 * 4, self.mem.f32(joint_data + axis as u32 * 4) + offset);
            joint_data += 12;
        }

        // Fix the model for bone length and stuff...
        if !self.input.key_down[SCANCODE_F] {
            self.render_fix_model_to_bone_length(start_data, frame, 9999);
        }
        self.render_generate_bone_normals(start_data, frame);
    }

    /// This function copies the marked frame to the given one...
    pub fn render_copy_frame(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        let start_data = data;
        data += 3;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        let last_frame = self.render.render_marked_frame;
        if frame >= num_bone_frame {
            return;
        }
        if last_frame >= num_bone_frame {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut last_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + last_frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        if self.mem[last_frame_data + 2] != base_model {
            last_frame_data = frame_data;
        }
        if last_frame_data == frame_data {
            return; // Copying to same frame...
        }
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 4;
        let mut num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        frame_data += 11;
        last_frame_data += 11;

        // Do the joint/bone copy...
        num_joint = num_joint * 3 + num_bone * 6;
        for _i in 0..num_joint {
            self.mem.set_f32(frame_data, self.mem.f32(last_frame_data));
            frame_data += 4;
            last_frame_data += 4;
        }

        // Do the shadow copy...
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            if self.mem[last_frame_data] != 0 && self.mem[frame_data] != 0 {
                // All are turned on...  Do a copy...
                self.mem[frame_data] = self.mem[last_frame_data];
                frame_data += 1;
                last_frame_data += 1;
                for _j in 0..8u16 {
                    self.mem.set_f32(frame_data, self.mem.f32(last_frame_data));
                    frame_data += 4;
                    last_frame_data += 4;
                }
            } else {
                // At least one is off...  Skip 'em...
                if self.mem[frame_data] == 0 {
                    frame_data += 1;
                } else {
                    frame_data += 33;
                }
                if self.mem[last_frame_data] == 0 {
                    last_frame_data += 1;
                } else {
                    last_frame_data += 33;
                }
            }
        }

        // Fix the model for bone length and stuff...
        self.render_fix_model_to_bone_length(start_data, frame, 9999);
        self.render_generate_bone_normals(start_data, frame);
    }

    /// This function takes the given shadow layer for the given frame and applies it
    /// across all frames of the RDY file...  Rotates and scales the shadow layer to
    /// represent the selected vertices...
    pub fn render_auto_shadow(&mut self, mut data: Ptr, mut frame: u16, shadow: u8) {
        let stack = self.mem.enter();
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        // Error check...
        if shadow > MAX_DDD_SHADOW_TEXTURE as u8 || self.render.select_num < 1 {
            self.mem.leave(stack);
            return;
        }

        // Read the model's header block...
        data += 2;
        data += 1;
        let detail_level: u8 = 0;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            frame = 0;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let block_start = data;
        let mut original_centrid_xy: [f32; 2] = [0.0; 2];

        // Find the centrid (xy) for the selected vertices...
        original_centrid_xy[X] = 0.0;
        original_centrid_xy[Y] = 0.0;
        for vertex in 0..self.render.select_num {
            original_centrid_xy[X] += self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4));
            original_centrid_xy[Y] += self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4) + 4);
        }
        original_centrid_xy[X] /= self.render.select_num as f32;
        original_centrid_xy[Y] /= self.render.select_num as f32;
        log!("INFO:   Original centrid at {:.6}, {:.6}", original_centrid_xy[X], original_centrid_xy[Y]);

        // Find the average distance (xy) from the centrid to each selected vertex...
        // Find the angle (topview) from the centrid to each selected vertex too...
        let mut original_centrid_distance: f32 = 0.0;
        self.mem.set_f32(vector_xyz + 8, 0.0);
        for vertex in 0..self.render.select_num {
            self.mem.set_f32(
                vector_xyz,
                self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4)) - original_centrid_xy[X],
            );
            self.mem.set_f32(
                vector_xyz + 4,
                self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4) + 4) - original_centrid_xy[Y],
            );
            original_centrid_distance += self.vector_length(vector_xyz);
            self.render.original_vertex_angle[vertex as usize] =
                (f64::atan2(self.mem.f32(vector_xyz + 4) as f64, self.mem.f32(vector_xyz) as f64) * 65536.0
                    / (2.0 * PI as f64)) as i32 as i16 as u16;
        }
        original_centrid_distance /= self.render.select_num as f32;
        log!("INFO:   Original (frame {}) centrid distance is {:.6}", frame, original_centrid_distance);

        // Find the original base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let original_base_model = self.mem[frame_data + 2];

        // Find and remember the shadow data for the original frame...
        data = data + original_base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        let mut num_joint = self.mem.u16(base_model_data + 4);
        let mut num_bone = self.mem.u16(base_model_data + 6);
        frame_data = frame_data + 24 * num_bone as u32 + 12 * num_joint as u32 + 11;
        let mut alpha: u8;
        // Skip through to the selected shadow layer...
        for _j in 0..shadow as u16 {
            alpha = self.mem[frame_data];
            frame_data += 1;
            if alpha > 0 {
                frame_data += 32;
            }
        }
        alpha = self.mem[frame_data];
        frame_data += 1;
        let mut original_corner_xy: [[f32; 2]; 4] = [[0.0; 2]; 4];
        if alpha != 0 {
            // Remember the shadow coordinates for the original frame...
            for j in 0..4u16 {
                original_corner_xy[j as usize][X] = self.mem.f32(frame_data);
                frame_data += 4;
                original_corner_xy[j as usize][Y] = self.mem.f32(frame_data);
                frame_data += 4;
                original_corner_xy[j as usize][X] -= original_centrid_xy[X];
                original_corner_xy[j as usize][Y] -= original_centrid_xy[Y];
            }
        } else {
            // Shadow layer isn't active...  That's not gonna work...
            self.mem.leave(stack);
            return;
        }
        let mut current_centrid_xy: [f32; 2] = [0.0; 2];
        let mut scale: f32;

        // Read through each frame of the model...
        for i in 0..num_bone_frame {
            // Go to the current base model
            data = block_start;
            frame_data =
                self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + i as u32 * BONE_FRAME_ENTRY_SIZE);
            let base_model = self.mem[frame_data + 2];
            if self.mem[frame_data] > 0 && i != frame && base_model == original_base_model {
                // Generate the vertex coordinates for this frame...
                data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
                base_model_data = self.rdy_read_ptr(data, data_start);
                data += 16;
                let bone_data = self.rdy_read_ptr(data, data_start);
                num_joint = self.mem.u16(base_model_data + 4);
                num_bone = self.mem.u16(base_model_data + 6);
                frame_data += 11;
                self.render_bone_frame(base_model_data, bone_data, frame_data);

                // Find the centrid of the selected vertices (should now be in different locations from before)
                current_centrid_xy[X] = 0.0;
                current_centrid_xy[Y] = 0.0;
                for vertex in 0..self.render.select_num {
                    current_centrid_xy[X] += self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4));
                    current_centrid_xy[Y] += self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4) + 4);
                }
                current_centrid_xy[X] /= self.render.select_num as f32;
                current_centrid_xy[Y] /= self.render.select_num as f32;
                log!(
                    "INFO:   Current (frame {}) centrid at {:.6}, {:.6}",
                    i,
                    current_centrid_xy[X],
                    current_centrid_xy[Y]
                );

                // Find the new average distance from the centrid for each of the selected vertices...
                // Find the average difference in angle for each of the selected vertices too (as compared to the original)...
                let mut current_centrid_distance: f32 = 0.0;
                self.mem.set_f32(vector_xyz + 8, 0.0);
                let mut average_vertex_angle_change: i32 = 0;
                for vertex in 0..self.render.select_num {
                    self.mem.set_f32(
                        vector_xyz,
                        self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4)) - current_centrid_xy[X],
                    );
                    self.mem.set_f32(
                        vector_xyz + 4,
                        self.mem.f32(self.mem.u32(SELECT_DATA + vertex as u32 * 4) + 4) - current_centrid_xy[Y],
                    );
                    current_centrid_distance += self.vector_length(vector_xyz);
                    let current_vertex_angle =
                        (f64::atan2(self.mem.f32(vector_xyz + 4) as f64, self.mem.f32(vector_xyz) as f64) * 65536.0
                            / (2.0 * PI as f64)) as i32 as i16 as u16;

                    let current_vertex_angle_change =
                        current_vertex_angle as i16 - self.render.original_vertex_angle[vertex as usize] as i16;
                    average_vertex_angle_change -= current_vertex_angle_change as i32;
                }
                current_centrid_distance /= self.render.select_num as f32;
                average_vertex_angle_change /= self.render.select_num as i32;
                log!("INFO:   Current centrid distance is {:.6}", current_centrid_distance);
                log!(
                    "INFO:   Average angle change is {:.6} degrees",
                    average_vertex_angle_change as f32 * 360.0 / 65536.0
                );

                // Jump ahead to the shadow data for this frame...
                frame_data = frame_data + 24 * num_bone as u32 + 12 * num_joint as u32;

                // Skip through to the selected shadow layer...
                for _j in 0..shadow as u16 {
                    alpha = self.mem[frame_data];
                    frame_data += 1;
                    if alpha > 0 {
                        frame_data += 32;
                    }
                }
                alpha = self.mem[frame_data];
                frame_data += 1;
                if alpha != 0 {
                    // Apply the original shadow coordinates to the new frame, based on centrid
                    // location, average angle difference, and average distance difference....
                    // Note: Shadow must be turned on in frame for autoshadow to work...
                    let angle = average_vertex_angle_change as f32 * 2.0 * PI / 65536.0;
                    let sine = sin(angle);
                    let cosine = cos(angle);
                    if original_centrid_distance < 0.000001 {
                        scale = 1.0;
                    } else {
                        scale = current_centrid_distance / original_centrid_distance;
                    }

                    for j in 0..4u16 {
                        if j == self.render.global_autoshadow_vertex as u16 || self.render.global_autoshadow_vertex > 3
                        {
                            self.mem.set_f32(
                                vector_xyz,
                                sine * original_corner_xy[j as usize][Y] + cosine * original_corner_xy[j as usize][X],
                            );
                            self.mem.set_f32(
                                vector_xyz + 4,
                                -sine * original_corner_xy[j as usize][X] + cosine * original_corner_xy[j as usize][Y],
                            );
                            self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) * scale);
                            self.mem.set_f32(vector_xyz + 4, self.mem.f32(vector_xyz + 4) * scale);
                            self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) + current_centrid_xy[X]);
                            self.mem.set_f32(vector_xyz + 4, self.mem.f32(vector_xyz + 4) + current_centrid_xy[Y]);

                            self.mem.set_f32(frame_data, self.mem.f32(vector_xyz));
                            frame_data += 4;
                            self.mem.set_f32(frame_data, self.mem.f32(vector_xyz + 4));
                            frame_data += 4;
                        } else {
                            frame_data += 8;
                        }
                    }
                }
            }
        }
        self.mem.leave(stack);
    }

    /// This function averages the joint positions of the current frame with those of the
    /// next and last frames, provided that all of those frames use the same base model.
    /// Also interpolates shadow vertex coordinates...
    pub fn render_interpolate(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        let start_data = data;
        data += 3;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        let mut next_frame = frame + 1;
        if next_frame >= num_bone_frame {
            next_frame = frame;
        }
        let mut last_frame = frame;
        last_frame = last_frame.saturating_sub(1);
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut next_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + next_frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut last_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + last_frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        if self.mem[next_frame_data + 2] != base_model {
            next_frame_data = frame_data;
        }
        if self.mem[last_frame_data + 2] != base_model {
            last_frame_data = frame_data;
        }
        if self.mem[next_frame_data] != self.mem[frame_data] {
            next_frame_data = frame_data;
        }
        if self.mem[last_frame_data] != self.mem[frame_data] {
            last_frame_data = frame_data;
        }
        if next_frame_data == frame_data {
            // Find first frame of this action...
            next_frame = frame;
            let mut looking = true;
            while looking {
                if next_frame > 0 {
                    next_frame -= 1;
                    next_frame_data = self.mem.u32(
                        data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX
                            + next_frame as u32 * BONE_FRAME_ENTRY_SIZE,
                    );
                    if self.mem[next_frame_data + 2] != base_model {
                        looking = false;
                    }
                    if self.mem[next_frame_data] != self.mem[frame_data] {
                        looking = false;
                    }
                    if !looking {
                        next_frame += 1;
                        next_frame_data = self.mem.u32(
                            data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX
                                + next_frame as u32 * BONE_FRAME_ENTRY_SIZE,
                        );
                    }
                } else {
                    looking = false;
                    next_frame = frame;
                    next_frame_data = frame_data;
                }
            }
        }
        if last_frame_data == frame_data {
            // Find the final frame of this action...
            last_frame = frame;
            let mut looking = true;
            while looking {
                if (last_frame as i32) < num_bone_frame as i32 - 1 {
                    last_frame += 1;
                    last_frame_data = self.mem.u32(
                        data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX
                            + last_frame as u32 * BONE_FRAME_ENTRY_SIZE,
                    );
                    if self.mem[last_frame_data + 2] != base_model {
                        looking = false;
                    }
                    if self.mem[last_frame_data] != self.mem[frame_data] {
                        looking = false;
                    }
                    if !looking {
                        last_frame -= 1;
                        last_frame_data = self.mem.u32(
                            data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX
                                + last_frame as u32 * BONE_FRAME_ENTRY_SIZE,
                        );
                    }
                } else {
                    looking = false;
                    last_frame = frame;
                    last_frame_data = frame_data;
                }
            }
        }

        if next_frame_data == last_frame_data {
            return;
        }
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 4;
        let mut num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let mut num_bone = self.mem.u16(base_model_data);
        frame_data += 11;
        next_frame_data += 11;
        last_frame_data += 11;

        // Interpolate bone normals
        num_bone *= 6;
        for _i in 0..num_bone {
            self.mem.set_f32(
                frame_data,
                (self.mem.f32(frame_data)
                    + self.mem.f32(frame_data)
                    + self.mem.f32(next_frame_data)
                    + self.mem.f32(last_frame_data))
                    * 0.25,
            );
            frame_data += 4;
            next_frame_data += 4;
            last_frame_data += 4;
        }

        // Interpolate joint positions
        num_joint *= 3;
        for _i in 0..num_joint {
            self.mem.set_f32(
                frame_data,
                (self.mem.f32(frame_data)
                    + self.mem.f32(frame_data)
                    + self.mem.f32(next_frame_data)
                    + self.mem.f32(last_frame_data))
                    * 0.25,
            );
            frame_data += 4;
            next_frame_data += 4;
            last_frame_data += 4;
        }

        // Do the shadow interpolations...
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            if self.mem[next_frame_data] != 0 && self.mem[last_frame_data] != 0 && self.mem[frame_data] != 0 {
                // All are turned on...  Do an interpolation...
                let mut j = self.mem[frame_data] as u16;
                j += self.mem[frame_data] as u16;
                j += self.mem[next_frame_data] as u16;
                j += self.mem[last_frame_data] as u16;
                self.mem[frame_data] = (j >> 2) as u8;
                frame_data += 1;
                next_frame_data += 1;
                last_frame_data += 1;
                for _j in 0..8u16 {
                    self.mem.set_f32(
                        frame_data,
                        (self.mem.f32(frame_data)
                            + self.mem.f32(frame_data)
                            + self.mem.f32(next_frame_data)
                            + self.mem.f32(last_frame_data))
                            * 0.25,
                    );
                    frame_data += 4;
                    next_frame_data += 4;
                    last_frame_data += 4;
                }
            } else {
                // At least one is off...  Skip 'em...
                if self.mem[frame_data] == 0 {
                    frame_data += 1;
                } else {
                    frame_data += 33;
                }
                if self.mem[next_frame_data] == 0 {
                    next_frame_data += 1;
                } else {
                    next_frame_data += 33;
                }
                if self.mem[last_frame_data] == 0 {
                    last_frame_data += 1;
                } else {
                    last_frame_data += 33;
                }
            }
        }

        // Fix the model for bone length and stuff...
        if !self.input.key_down[SCANCODE_F] {
            self.render_fix_model_to_bone_length(start_data, frame, 9999);
        }
        self.render_generate_bone_normals(start_data, frame);
    }

    /// This function resets the shadow vertex coordinates of the given frame to those
    /// of the last frame...
    pub fn render_shadow_reset(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        data += 3;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        let mut last_frame = frame;
        last_frame = last_frame.saturating_sub(1);
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let mut frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut last_frame_data = self
            .mem
            .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + last_frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        if self.mem[last_frame_data + 2] != base_model {
            return;
        }
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        base_model_data += 4;
        let mut num_joint = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_bone = self.mem.u16(base_model_data);
        frame_data += 11;
        last_frame_data += 11;

        // Skip the joint positions...
        num_joint = num_joint * 3 + num_bone * 6;
        frame_data += num_joint as u32 * 4;
        last_frame_data += num_joint as u32 * 4;

        // Do the shadow copy...
        for _i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
            if self.mem[last_frame_data] != 0 && self.mem[frame_data] != 0 {
                // All are turned on...  Do an interpolation...
                self.mem[frame_data] = self.mem[last_frame_data];
                frame_data += 1;
                last_frame_data += 1;
                for _j in 0..8u16 {
                    self.mem.set_f32(frame_data, self.mem.f32(last_frame_data));
                    frame_data += 4;
                    last_frame_data += 4;
                }
            } else {
                // At least one is off...  Skip 'em...
                if self.mem[frame_data] == 0 {
                    frame_data += 1;
                } else {
                    frame_data += 33;
                }
                if self.mem[last_frame_data] == 0 {
                    last_frame_data += 1;
                } else {
                    last_frame_data += 33;
                }
            }
        }
    }
}
