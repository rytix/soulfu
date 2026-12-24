// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Using files that were changed while the game runs, by the editors or by the network.

use crate::prelude::*;

const UPDATE_END: u8 = 1;
const UPDATE_RECOMPILE: u8 = 2;
const UPDATE_SDFSAVE: u8 = 3;
const UPDATE_SDFREORGANIZE: u8 = 4;

impl Game {
    /// Does one of the UPDATE_ things.  Returns false if the scripts were compiled again, because the current
    /// one can't go on then.
    pub fn update_files(&mut self, what: u8) -> bool {
        match what {
            UPDATE_END => {
                if self.datafile.update_performed {
                    self.use_updated_files();
                }
            }
            UPDATE_RECOMPILE => self.recompile_updated_scripts(),
            UPDATE_SDFSAVE => {
                self.sdf_save(SDF_PATH);
            }
            UPDATE_SDFREORGANIZE => self.sdf_reorganize_index(),
            _ => {
                // Reload all of the textures...
                self.display_unload_all_textures();
                self.display_load_all_textures();
            }
        }
        what != UPDATE_RECOMPILE
    }

    fn use_updated_files(&mut self) {
        // Unload all of the textures from the graphics card
        self.display_unload_all_textures();

        // Stop playing any sounds
        self.sound_reset_channels();

        // Decompress any changed data files (ogg, jpg, pcx, etc...)  Overwrites old RAW and RGB and EKO files...
        self.sdf_decode(SDF_FLAG_WAS_UPDATED, false);
        self.ddd_magic_update_thing(SDF_FLAG_WAS_UPDATED);
        self.render_crunch_all(SDF_FLAG_WAS_UPDATED);
        if !DEVTOOL {
            self.compiler.compiler_error = false;
        }
        while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}

        // Twiddle this and that
        self.datafile.update_active = false;
        self.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);
        self.message.sanitize_file = NULL;
        if !DEVTOOL {
            self.message_reset();
        }
        self.message_setup();

        // Update addresses so things don't explode...
        self.damage_setup();
        self.display_kanji_setup();
        self.run_setup_scripts();

        // Reload the new textures
        self.display_load_all_textures();
    }

    fn recompile_updated_scripts(&mut self) {
        // Get script names for each object
        self.obj_recompile_start();

        // Recompile all of the SRC files that've been updated...
        crate::base::logfile::reset_errors();
        self.src_define_setup();
        self.compiler.compiler_error = false;
        self.src_stage_compile(SRC_HEADERIZE, SDF_FLAG_WAS_UPDATED);
        self.src_stage_compile(SRC_COMPILERIZE, SDF_FLAG_WAS_UPDATED);

        // Relink the RUN files...
        while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}
        self.damage_setup(); // Need to keep track of PNUMBER.RUN...

        // Fill in the object script addresses based on the names...
        self.obj_recompile_end();
        self.run_setup_scripts();
    }

    /// Find and run LANGUAGE.Setup() and ITEMREG.Setup()...
    fn run_setup_scripts(&mut self) {
        for name in ["LANGUAGE", "ITEMREG"] {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
            if index != NULL {
                let script = self.sdf_index_get_data(index);
                self.run_script_function(script, FAST_FUNCTION_SETUP, self.common.mainbuffer);
            }
        }
    }
}
