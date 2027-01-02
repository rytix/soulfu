//! SoulFu - 3D Rogue-like dungeon crawler
//!
//! Copyright (C) 2007 Aaron Bishop
//!
//! This program is free software: you can redistribute it and/or modify it under the terms of the
//! GNU General Public License as published by the Free Software Foundation, either version 3 of the
//! License, or (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY;
//! without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See
//! the GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License along with this program.  If
//! not, see <http://www.gnu.org/licenses/>.

// Not even a macro can bring it in.
#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod base;
mod editor;
mod engine;
mod game;
mod graphics;
mod network;
mod platform;
mod playtest;
mod prelude;
mod script;
mod sound;
mod ui;
mod world;

use base::logfile;
use prelude::*;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// TRUE if this is a developer build, which has the script, model and room editors.
pub const DEVTOOL: bool = cfg!(feature = "devtool");

/// Where the player's settings and saved games are kept: the .soulfu folder in the home folder.
fn home_path(filename: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let folder = PathBuf::from(home).join(".soulfu");
    if let Err(e) = std::fs::create_dir_all(&folder) {
        log!("ERROR:  Could not create directory {}...  {e}", folder.display());
        return None;
    }
    Some(folder.join(filename))
}

impl Game {
    /// Adds or replaces CONFIG.DAT in the archive...
    fn load_config(&mut self, path: &Path) -> bool {
        let Ok(contents) = std::fs::read(path) else { return false };
        let index = self.sdf_find_index("CONFIG.DAT");
        if index != NULL {
            let size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
            if contents.len() < size as usize {
                log!("ERROR:  {} is too short, using the default settings", path.display());
                return false;
            }
        }
        if !self.sdf_has_index_room() {
            log!("ERROR:  No room to replace CONFIG.DAT, keeping the existing settings");
            return false;
        }
        self.sdf_delete_file("CONFIG.DAT");
        let stack = self.mem.enter();
        let name = self.mem.alloca(16);
        self.mem.set_str(name, "CONFIG");
        let added = self.sdf_add_decoded(name, SDF_FILE_IS_DAT, &contents);
        self.datafile.update_performed = added;
        self.mem.leave(stack);
        added
    }

    /// Save a complete configuration atomically, without truncating the previous file on failure.
    fn save_config(&self, path: &Path) -> bool {
        let index = self.sdf_find_index("CONFIG.DAT");
        if index == NULL {
            return false;
        }
        let size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
        let contents = self.mem.slice(self.sdf_index_get_data(index), size);
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let result = std::fs::write(&temporary, contents).and_then(|()| std::fs::rename(&temporary, path));
        if let Err(e) = result {
            log!("ERROR:  Couldn't save {}...  {e}", path.display());
            let _ = std::fs::remove_file(&temporary);
            return false;
        }
        log!("INFO:   Saved settings to {}", path.display());
        true
    }

    /// The settings and controls windows save as soon as the player confirms them.
    pub(crate) fn persist_config(&self) -> bool {
        let path = home_path("CONFIG.DAT").unwrap_or_else(|| PathBuf::from("CONFIG.DAT"));
        self.save_config(&path)
    }

    /// Opens the display with the settings from the config file...
    fn setup_display(&mut self) -> Result<(), String> {
        let index = self.sdf_find_filetype("CONFIG", SDF_FILE_IS_DAT);
        if index == NULL {
            return Err("No config file present".into());
        }
        let config = self.sdf_index_get_data(index);
        // Language is normally registered by LANGUAGE.SRC later. Only the loading
        // label needs this early, read-only choice from the same existing config byte.
        const LANGUAGE_NAMES: [&str; 7] = ["ENGLISH","FRENCH","GERMAN","ITALIAN","POLISH","SPANISH","PTBR"];
        let language = self.mem[config + 67] as usize;
        if let Some(name) = LANGUAGE_NAMES.get(language) {
            if self.sdf_find_filetype(name, SDF_FILE_IS_LAN) != NULL { self.engine.user_language = language as u8; }
        }
        let mut screen_size = (self.mem[config + 68] & (MAX_SCREEN_SIZES - 1) as u8) as usize;
        self.display.volumetric_shadows_on = self.mem[config + 71] & 1 != 0;
        let full_screen = self.mem[config + 72] != 0;
        self.display.mip_map_active = self.mem[config + 98] as _;
        self.display.fast_and_ugly_active = self.mem[config + 101] as _;
        log!("INFO:   Config file read okay...");

        // Auto-detect resolution only for fresh/default config (screen_size 0 = 320x200)
        if screen_size == 0 {
            let (w, h) = self.platform.desktop_size();
            let sizes = self.display.screen_sizes_xy;
            let fits = |i: &usize| sizes[*i][X] > 0 && sizes[*i][X] as u32 <= w && sizes[*i][Y] as u32 <= h;
            // The first of the widest ones...
            screen_size = (0..sizes.len()).rev().filter(fits).max_by_key(|i| sizes[*i][X]).unwrap_or(0);
            log!(
                "INFO:   Auto-detected resolution {}x{} for {w}x{h} display",
                sizes[screen_size][X],
                sizes[screen_size][Y]
            );

            // Write back so the settings menu shows the correct resolution
            self.mem[config + 68] = screen_size as u8;
        }
        let [w, h] = self.display.screen_sizes_xy[screen_size];
        if !self.display_setup((w, h), full_screen) {
            return Err("display_setup() failed".into());
        }
        Ok(())
    }

    /// Loads everything, up to the title screen...
    fn setup(&mut self, config_path: Option<&Path>) -> Result<(), String> {
        let startup_begin = std::time::Instant::now();
        let mut stage_begin = startup_begin;
        self.get_mainbuffer();
        if !self.sdf_load(DATAFILE_PATH) {
            return Err("sdf_load() failed".into());
        }
        log!("INFO:   Startup archive read and memory: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        self.display_kanji_setup();
        log!("INFO:   SoulFu version {}", env!("CARGO_PKG_VERSION"));
        self.generate_game_seed();
        log!("INFO:   ------------------------------------------");

        // Load the player's config file, or one that's next to the game...
        let loaded = config_path.is_some_and(|path| self.load_config(path));
        if !loaded {
            self.load_config(Path::new("CONFIG.DAT"));
        }
        self.setup_display()?;
        log!("INFO:   Startup display and settings: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();

        // Draw a please wait type of thing onscreen...
        self.prepare_startup_atlas();
        self.display_loadin(0.0);
        self.sine_table_setup();
        if !self.random_setup(self.random.game_seed as _) {
            return Err("random_setup() failed".into());
        }
        if !self.load_definitions() {
            return Err("load_definitions() failed".into());
        }

        log!("INFO:   Startup bootstrap image and definitions: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        // Decode all of the files...
        self.sdf_decode(SDF_ALL, true);
        log!("INFO:   Startup asset decode: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        self.ddd_magic_update_thing(SDF_ALL);
        self.display_loadin(0.50);
        log!("INFO:   Startup model references and normals: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        self.render_crunch_all(SDF_ALL);
        self.display_loadin(0.60);
        log!("INFO:   Startup model geometry preparation: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        self.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);

        // set-up the messaging system
        self.message_reset();
        self.message_setup();

        // The scripts in the archive have already gone through the other compilation stages
        self.compiler.has_errors = false;
        self.link_scripts();
        self.display_loadin(0.90);
        log!("INFO:   Startup script linking and messages: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();

        self.damage_setup();
        self.input_setup();
        self.startup_refresh();
        self.sound_setup();
        self.startup_refresh();
        self.page_setup();
        self.render_shadow_setup();
        self.startup_refresh();
        self.water_setup();
        self.water_drown_delay_setup();
        self.character_action_setup();
        log!("INFO:   Startup runtime and sound preparation: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();
        self.display_load_startup_textures();
        self.display_loadin(1.00);
        log!("INFO:   Startup texture preparation and final frame: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0);
        stage_begin = std::time::Instant::now();

        // Start by spawning the first window object...  Main menu/Title...
        self.obj_setup();
        self.object.promotion_count = 0;
        let script = self.sdf_find_filetype("WSTART", SDF_FILE_IS_RUN);
        if script != NULL {
            let script = self.sdf_index_get_data(script);
            self.obj_spawn(
                WINDOW,
                self.display.virtual_x / 2.0,
                self.display.virtual_y / 2.0,
                0.0,
                script,
                MAX_WINDOW as _,
            );
            for i in 0..self.object.promotion_count as usize {
                self.promote_window(self.object.promotion_buffer[i] as _);
            }
        }
        log!("INFO:   Startup first menu state: {:.1} ms; total setup: {:.1} ms", stage_begin.elapsed().as_secs_f64() * 1000.0, startup_begin.elapsed().as_secs_f64() * 1000.0);
        Ok(())
    }
}

/// The game data archive...
const DATAFILE_PATH: &str = "datafile.sdf";

/// Makes the archive from the loose files: soulfu --pack [data folder] [language folder] [archive]
fn pack(folders: &[String]) -> Result<(), String> {
    let argument = |i: usize, default| folders.get(i).map_or(default, String::as_str);
    let (data, languages) = (Path::new(argument(0, "datadir")), Path::new(argument(1, "language")));
    Box::<Game>::default().build_archive(data, languages, argument(2, DATAFILE_PATH))
}

/// Builds the archive if there's none yet, and plays the game...
fn play() -> Result<(), String> {
    if !Path::new(DATAFILE_PATH).exists() && Path::new("datadir").is_dir() {
        log!("INFO:   There's no {DATAFILE_PATH}, so it's made from the loose files...");
        pack(&[])?;
    }
    let config_path = home_path("CONFIG.DAT");
    let mut game = Box::<Game>::default();
    game.setup(config_path.as_deref())?;

    // Do the main loop...
    game.main_loop();

    // Export the config file to disk, so we don't need to save the whole datafile
    game.save_config(config_path.as_deref().unwrap_or(Path::new("CONFIG.DAT")));
    Ok(())
}

fn main() -> ExitCode {
    logfile::open_logfile();
    log!("INFO:   ------------------------------------------");
    std::panic::set_hook(Box::new(|info| {
        log!("ERROR:  {info}");
        eprintln!("{info}");
        if std::thread::current().name() == Some("main") {
            platform::show_error(&format!("SoulFu had to stop because of an error in the game:\n\n{info}"));
        }
    }));
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let packing = arguments.first().is_some_and(|argument| argument == "--pack");
    let result = match &arguments[..] {
        [first, folders @ ..] if first == "--pack" => pack(folders),
        [first, inputs, frames] if cfg!(debug_assertions) && first == "--playtest" => {
            playtest::start(inputs, frames).and_then(|()| play())
        }
        _ => play(),
    };
    if let Err(e) = &result {
        log!("ERROR:  {e}");
        eprintln!("{e}");
        if !packing {
            platform::show_error(&format!(
                "SoulFu can't start: {e}\n\nThere may be more about it in {}.",
                logfile::PATH
            ));
        }
    }
    logfile::close_logfile();
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
