// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Writes files of the archive to the disk, in the formats that they're made from.

use crate::prelude::*;

impl Game {
    /// This function writes a single file from memory to disk.  The function should return
    /// FALSE if there's a problem writing, or TRUE if it all worked.
    pub fn sdf_export_file(&mut self, filename: Ptr, mut filename_path: Ptr) -> bool {
        if NULL == filename_path {
            filename_path = filename;
        }

        // See if we can find the file
        let mut read = self.sdf_find_index(filename);
        let mut length: i32 = 0;
        if read != NULL {
            if DEVTOOL {
                // Export RDY files as DDD...
                length = self.mem.strlen(filename);
                if length > 4
                    && (self.mem[filename + (length as u32 - 3)] == b'R'
                        || self.mem[filename + (length as u32 - 3)] == b'r')
                    && (self.mem[filename + (length as u32 - 2)] == b'D'
                        || self.mem[filename + (length as u32 - 2)] == b'd')
                    && (self.mem[filename + (length as u32 - 1)] == b'Y'
                        || self.mem[filename + (length as u32 - 1)] == b'y')
                {
                    self.mem[filename + (length as u32 - 3)] = b'D';
                    self.mem[filename + (length as u32 - 2)] = b'D';
                    self.mem[filename + (length as u32 - 1)] = b'D';
                }
            }
            let openfile = self.fopen(filename_path, "wb");
            if openfile != NULL {
                // Get the size and data location
                let file_type = self.mem[read + 4] & 15;
                let mut size = self.sdf_read_unsigned_int(read + 4) & 0x00FFFFFF;
                read = self.sdf_index_get_data(read);

                // Export RDY files as DDD...
                if DEVTOOL && file_type == SDF_FILE_IS_RDY {
                    if DEVTOOL {
                        log!("INFO:   Exporting RDY file ({})", self.mem.str(filename));
                    }
                    // Put the name back to how we found it...
                    let start_data = read;
                    if length > 4 {
                        self.mem[filename + (length as u32 - 3)] = b'R';
                        self.mem[filename + (length as u32 - 2)] = b'D';
                        self.mem[filename + (length as u32 - 1)] = b'Y';
                    }
                    if DEVTOOL {
                        log!("INFO:   Restored filename ({})", self.mem.str(filename));
                    }

                    // Figure out the optimal number to use for scale...
                    let flags = self.mem.u16(read);
                    read += 2;
                    let num_detail_level = self.mem[read];
                    read += 1;
                    let num_base_model = self.mem[read];
                    read += 1;
                    let num_bone_frame = self.mem.u16(read);
                    read += 2;
                    let mut data_index_list = read + 256 + MAX_DDD_SHADOW_TEXTURE;
                    let data_index_list_start = data_index_list;
                    let mut max_distance: f32 = 1.0;
                    if DEVTOOL {
                        log!("INFO:   Starting detail levels");
                    }
                    for _i in 0..num_detail_level as u16 {
                        for _j in 0..num_base_model as u16 {
                            let mut data_temp = self.mem.u32(data_index_list);
                            data_index_list += 20;
                            let num_vertex = self.mem.u16(data_temp);
                            data_temp += 8;
                            if DEVTOOL {
                                log!("INFO:   Num vertex = {}", num_vertex);
                            }
                            for k in 0..num_vertex {
                                let mut x = self.mem.f32(data_temp);
                                data_temp += 4;
                                let mut y = self.mem.f32(data_temp);
                                data_temp += 4;
                                let mut z = self.mem.f32(data_temp);
                                data_temp += 4;
                                if DEVTOOL {
                                    log!("INFO:     Vertex {} at ({:.6}, {:.6}, {:.6})", k, x, y, z);
                                }
                                data_temp += 52;
                                x = x.abs();
                                y = y.abs();
                                z = z.abs();
                                if x > max_distance {
                                    max_distance = x;
                                }
                                if y > max_distance {
                                    max_distance = y;
                                }
                                if z > max_distance {
                                    max_distance = z;
                                }
                            }
                        }
                    }
                    if DEVTOOL {
                        log!("INFO:   Got vertex scale...  {:.6}", max_distance);
                    }
                    for _i in 0..num_bone_frame {
                        // Find out how many joints in the base model for this frame...
                        let mut data_temp = self.mem.u32(data_index_list);
                        let base_model = self.mem[data_temp + 2] as u16;
                        data_temp = self.mem.u32(data_index_list_start + base_model as u32 * 20);
                        data_temp += 4;
                        let num_joint = self.mem.u16(data_temp);
                        data_temp += 2;
                        let num_bone = self.mem.u16(data_temp);
                        data_temp = self.mem.u32(data_index_list);
                        data_index_list += 4;
                        data_temp += num_bone as u32 * 24 + 11;
                        for j in 0..num_joint {
                            let mut x = self.mem.f32(data_temp);
                            data_temp += 4;
                            let mut y = self.mem.f32(data_temp);
                            data_temp += 4;
                            let mut z = self.mem.f32(data_temp);
                            data_temp += 4;
                            if DEVTOOL {
                                log!("INFO:     Joint {} at ({:.6}, {:.6}, {:.6})", j, x, y, z);
                            }
                            x = x.abs();
                            y = y.abs();
                            z = z.abs();
                            if x > max_distance {
                                max_distance = x;
                            }
                            if y > max_distance {
                                max_distance = y;
                            }
                            if z > max_distance {
                                max_distance = z;
                            }
                        }
                        for j in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                            let k = self.mem[data_temp] as u16;
                            data_temp += 1;
                            if DEVTOOL {
                                log!("INFO:     Shadow {} alpha = {}", j, k);
                            }
                            if k != 0 {
                                for k in 0..4u16 {
                                    let mut x = self.mem.f32(data_temp);
                                    data_temp += 4;
                                    let mut y = self.mem.f32(data_temp);
                                    data_temp += 4;
                                    if DEVTOOL {
                                        log!("INFO:     Shadow vertex {} at ({:.6}, {:.6})", k, x, y);
                                    }
                                    x = x.abs();
                                    y = y.abs();
                                    if x > max_distance {
                                        max_distance = x;
                                    }
                                    if y > max_distance {
                                        max_distance = y;
                                    }
                                }
                            }
                        }
                    }
                    if DEVTOOL {
                        log!("INFO:   Got joint/shadow scale...  {:.6}", max_distance);
                    }

                    // Now write the data...
                    let mut i = max_distance as i32 as u16;
                    i += 1;
                    if DEVTOOL {
                        log!("INFO:   Starting to spit DDD file...");
                    }
                    {
                        self.files.put((i >> 8) as u8, openfile);
                        self.files.put(i as u8, openfile);
                    }
                    max_distance = i as f32;
                    if DEVTOOL {
                        log!("INFO:     Final max distance = {:.6}", max_distance);
                    }
                    {
                        self.files.put((flags >> 8) as u8, openfile);
                        self.files.put(flags as u8, openfile);
                    }
                    if DEVTOOL {
                        log!("INFO:     Flags = {}", flags);
                    }
                    {
                        self.files.put(0, openfile);
                    }
                    if DEVTOOL {
                        log!("INFO:     Padding = {}", 0);
                    }
                    {
                        self.files.put(num_base_model, openfile);
                    }
                    if DEVTOOL {
                        log!("INFO:     Num_base_model = {}", num_base_model);
                    }
                    {
                        self.files.put((num_bone_frame >> 8) as u8, openfile);
                        self.files.put(num_bone_frame as u8, openfile);
                    }
                    if DEVTOOL {
                        log!("INFO:     Num_bone_frame = {}", num_bone_frame);
                    }
                    // Skip action list...
                    read += 256;
                    for i in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                        let j = self.mem[read] as u16;
                        read += 1;
                        {
                            self.files.put(j as u8, openfile);
                        }
                        if DEVTOOL {
                            log!("INFO:     Shadow texture {} = {}", i, j);
                        }
                    }
                    // Spit out the external linkage, if it's valid...
                    if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
                        if DEVTOOL {
                            log!("INFO:     External linkage is valid, so spitting filename...");
                        }
                        let link_file_name = self.render_get_set_external_linkage(start_data, NULL);
                        let mut j: u16 = 0;
                        for i in 0..8u16 {
                            if j == 0 {
                                {
                                    self.files.put(self.mem[link_file_name + i as u32], openfile);
                                }
                                if DEVTOOL {
                                    if self.mem[link_file_name + i as u32] != 0 {
                                        log!("INFO:       {}", self.mem[link_file_name + i as u32] as char);
                                    } else {
                                        log!("INFO:       0");
                                    }
                                }
                                if self.mem[link_file_name + i as u32] == 0 {
                                    j += 1;
                                }
                            } else {
                                {
                                    self.files.put(0, openfile);
                                }
                                if DEVTOOL {
                                    log!("INFO:       0");
                                }
                            }
                        }
                    }
                    if DEVTOOL {
                        log!("INFO:     Done with Action Export...");
                    }

                    // Jump to first base model of last detail level...
                    read += (DETAIL_LEVEL_MAX - 1) * num_base_model as u32 * 20;
                    data_index_list = read;
                    for _i in 0..num_base_model as u16 {
                        let mut data_temp = self.mem.u32(read);
                        read += 20;
                        let num_vertex = self.mem.u16(data_temp);
                        data_temp += 2;
                        let num_tex_vertex = self.mem.u16(data_temp);
                        data_temp += 2;
                        let num_joint = self.mem.u16(data_temp);
                        data_temp += 2;
                        let num_bone = self.mem.u16(data_temp);
                        data_temp += 2;
                        {
                            self.files.put((num_vertex >> 8) as u8, openfile);
                            self.files.put(num_vertex as u8, openfile);
                        }
                        {
                            self.files.put((num_tex_vertex >> 8) as u8, openfile);
                            self.files.put(num_tex_vertex as u8, openfile);
                        }
                        {
                            self.files.put((num_joint >> 8) as u8, openfile);
                            self.files.put(num_joint as u8, openfile);
                        }
                        {
                            self.files.put((num_bone >> 8) as u8, openfile);
                            self.files.put(num_bone as u8, openfile);
                        }
                        for _j in 0..num_vertex {
                            // Vertex coordinates
                            let x = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                            data_temp += 4;
                            let y = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                            data_temp += 4;
                            let z = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                            data_temp += 4;
                            let mut k = x as i32 as i16 as u16;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            k = y as i32 as i16 as u16;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            k = z as i32 as i16 as u16;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            // Bone bindings and weighting
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            data_temp += 36; // Skip normal and scalar coordinates
                            data_temp += 13; // Skip padding
                        }
                        for _j in 0..num_tex_vertex {
                            let x = self.mem.f32(data_temp) * 256.0;
                            data_temp += 4;
                            let y = self.mem.f32(data_temp) * 256.0;
                            data_temp += 4;
                            let mut k = x as i32 as i16 as u16;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            k = y as i32 as i16 as u16;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                        }
                        for _j in 0..MAX_DDD_TEXTURE {
                            if self.mem[data_temp] != 0 {
                                {
                                    self.files.put(self.mem[data_temp], openfile);
                                }
                                data_temp += 1;
                                {
                                    self.files.put(self.mem[data_temp], openfile);
                                }
                                data_temp += 1;
                                {
                                    self.files.put(self.mem[data_temp], openfile);
                                }
                                data_temp += 1;
                                let num_strips = self.mem.u16(data_temp);
                                data_temp += 2;
                                {
                                    self.files.put((num_strips >> 8) as u8, openfile);
                                    self.files.put(num_strips as u8, openfile);
                                }
                                for _k in 0..num_strips {
                                    data_temp += 2; // Skip number of points, assume 3...
                                    for _b in 0..3u16 {
                                        let vertex = self.mem.u16(data_temp);
                                        data_temp += 2;
                                        let tex_vertex = self.mem.u16(data_temp);
                                        data_temp += 2;
                                        {
                                            self.files.put((vertex >> 8) as u8, openfile);
                                            self.files.put(vertex as u8, openfile);
                                        }
                                        {
                                            self.files.put((tex_vertex >> 8) as u8, openfile);
                                            self.files.put(tex_vertex as u8, openfile);
                                        }
                                    }
                                }
                                // No fans in Devtool...
                                data_temp += 2;
                            } else {
                                {
                                    self.files.put(0, openfile);
                                }
                                data_temp += 1;
                            }
                        }
                        for _j in 0..num_joint {
                            let k = (self.mem.f32(data_temp) / JOINT_COLLISION_SCALE) as i32 as u16;
                            {
                                self.files.put(k as u8, openfile);
                            }
                            data_temp += 4;
                        }
                        for _j in 0..num_bone {
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            let k = self.mem.u16(data_temp);
                            data_temp += 2;
                            let b = self.mem.u16(data_temp);
                            data_temp += 2;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            {
                                self.files.put((b >> 8) as u8, openfile);
                                self.files.put(b as u8, openfile);
                            }
                            data_temp += 4; // Skip bone length
                        }
                    }

                    // Jump to first frame of animation
                    if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                        let mut data_temp = self.mem.u32(read);
                        for _i in 0..num_bone_frame {
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            {
                                self.files.put(self.mem[data_temp], openfile);
                            }
                            data_temp += 1;
                            let base_model = self.mem[data_temp] as u16;
                            data_temp += 1;
                            {
                                self.files.put(base_model as u8, openfile);
                            }
                            let mut k = (self.mem.f32(data_temp) * 256.0) as i32 as i16 as u16;
                            data_temp += 4;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }
                            k = (self.mem.f32(data_temp) * 256.0) as i32 as i16 as u16;
                            data_temp += 4;
                            {
                                self.files.put((k >> 8) as u8, openfile);
                                self.files.put(k as u8, openfile);
                            }

                            let mut data_other = data_index_list + base_model as u32 * 20;
                            data_other = self.mem.u32(data_other);
                            data_other += 4;
                            let num_joint = self.mem.u16(data_other);
                            data_other += 2;
                            let num_bone = self.mem.u16(data_other);
                            for _j in 0..num_bone {
                                // Write forward normal
                                let mut x = self.mem.f32(data_temp);
                                data_temp += 4;
                                let mut y = self.mem.f32(data_temp);
                                data_temp += 4;
                                let mut z = self.mem.f32(data_temp);
                                data_temp += 4;
                                x *= 32767.0;
                                y *= 32767.0;
                                z *= 32767.0;
                                {
                                    self.files.put((x as i32 as i16 as i32 >> 8) as u8, openfile);
                                    self.files.put(x as i32 as i16 as u8, openfile);
                                }
                                {
                                    self.files.put((y as i32 as i16 as i32 >> 8) as u8, openfile);
                                    self.files.put(y as i32 as i16 as u8, openfile);
                                }
                                {
                                    self.files.put((z as i32 as i16 as i32 >> 8) as u8, openfile);
                                    self.files.put(z as i32 as i16 as u8, openfile);
                                }
                                // Skip side normal
                                data_temp += 12;
                            }
                            for _j in 0..num_joint {
                                let x = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                                data_temp += 4;
                                let y = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                                data_temp += 4;
                                let z = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                                data_temp += 4;
                                k = x as i32 as i16 as u16;
                                {
                                    self.files.put((k >> 8) as u8, openfile);
                                    self.files.put(k as u8, openfile);
                                }
                                k = y as i32 as i16 as u16;
                                {
                                    self.files.put((k >> 8) as u8, openfile);
                                    self.files.put(k as u8, openfile);
                                }
                                k = z as i32 as i16 as u16;
                                {
                                    self.files.put((k >> 8) as u8, openfile);
                                    self.files.put(k as u8, openfile);
                                }
                            }
                            for _k in 0..MAX_DDD_SHADOW_TEXTURE as u16 {
                                let c = self.mem[data_temp];
                                data_temp += 1; // Alpha
                                {
                                    self.files.put(c, openfile);
                                }
                                if c != 0 {
                                    for _c in 0..4u8 {
                                        let x = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                                        data_temp += 4;
                                        let y = self.mem.f32(data_temp) * DDD_SCALE_WEIGHT / max_distance;
                                        data_temp += 4;
                                        let mut b = x as i32 as i16 as u16;
                                        {
                                            self.files.put((b >> 8) as u8, openfile);
                                            self.files.put(b as u8, openfile);
                                        }
                                        b = y as i32 as i16 as u16;
                                        {
                                            self.files.put((b >> 8) as u8, openfile);
                                            self.files.put(b as u8, openfile);
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    if file_type == SDF_FILE_IS_TXT || file_type == SDF_FILE_IS_SRC || file_type == SDF_FILE_IS_LAN {
                        // Chop out language file header...
                        if file_type == SDF_FILE_IS_LAN {
                            let lan_lines = self.sdf_read_unsigned_int(read);
                            read = read + 4 + (lan_lines << 2);
                            size -= 4 + (lan_lines << 2);
                        }

                        // Write data in original format...  0D 0A style returns instead of null term...
                        while size > 0 {
                            if self.mem[read] == 0 {
                                self.files.write_str(openfile, "\r\n");
                            } else {
                                self.files.put(self.mem[read], openfile);
                            }
                            size -= 1;
                            read += 1;
                        }
                    } else {
                        if DEVTOOL && file_type == SDF_FILE_IS_SRF {
                            self.room_srf_build_waypoint_table(read);
                        }

                        // Write the raw data
                        self.fwrite(read, 1, size, openfile);
                    }
                }

                // Close the file
                self.files.close(openfile);
                log!("INFO:   Exported file {} from datafile...", self.mem.str(filename));
                return true;
            } else {
                log!("ERROR:  {} could not be opened for writing", self.mem.str(filename));
            }
        } else {
            log!("ERROR:  {} could not be found in datafile", self.mem.str(filename));
        }

        false
    }
}
