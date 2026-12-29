// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Where the game's global arrays live in memory, and what they start with.

use crate::base::defs::*;
use crate::base::mem::{Mem, Ptr};
use crate::world::object::{CHARACTER_SIZE, WINDOW_SIZE};
use std::mem::offset_of;

/// Lays the arrays out one after another and defines their addresses as constants.
macro_rules! layout {
    ($($(#[$doc:meta])* $name:ident: $ty:ty;)*) => {
        #[repr(C, align(16))]
        #[allow(non_snake_case)]
        struct Layout {
            // Address 0 is NULL
            reserved: [u8; 16],
            $($name: $ty,)*
        }
        $($(#[$doc])* pub const $name: Ptr = offset_of!(Layout, $name) as Ptr;)*
        pub const STATICS_END: Ptr = size_of::<Layout>() as Ptr;
    };
}

layout! {
    SCRIPT_MATRIX: [f32; 12];
    LOCAL_PLAYER_CHARACTER: [u16; 4];
    COLOR_TEMP: [u8; 4];
    WINDOW3D_CAMERA_XYZ: [f32; 3];
    WINDOW3D_TARGET_XYZ: [f32; 3];
    RUN_STRING: [[u8; 256]; 16];
    SDF_FILE_DATA_PTRS: [Ptr; SDF_LEGACY_FILE_CAPACITY as usize];
    /// The extension strings that the program recognizes
    SDF_EXTENSION: [[u8; 4]; 16];
    MAIN_CHARACTER_DATA: [[u8; CHARACTER_SIZE as usize]; 128];
    MAIN_PARTICLE_DATA: [[u8; 88]; 4096];
    MAIN_WINDOW_DATA: [[u8; WINDOW_SIZE as usize]; 16];
    MAIN_CHARACTER_SCRIPT_NAME: [[u8; 8]; 128];
    MAIN_PARTICLE_SCRIPT_NAME: [[u8; 8]; 4096];
    MAIN_WINDOW_SCRIPT_NAME: [[u8; 8]; 16];
    /// Palette data in 24-bit format
    PCX_PALETTE: [u8; 768];
    GLOBAL_BASE_NUM_VERTEX: u16;
    GLOBAL_BASE_NUM_TEX_VERTEX: u16;
    /// Points for the circle fade
    CIRCLE_XYZ: [[f32; 3]; 37];
    FADE_COLOR: [u8; 4];
    /// A matrix to speed up/simplify 3D drawing routines
    INITIAL_CAMERA_MATRIX: [f32; 16];
    /// A matrix to speed up/simplify 3D drawing routines
    ROTATE_CAMERA_MATRIX: [f32; 16];
    /// A matrix to setup window drawing routines
    WINDOW_CAMERA_MATRIX: [f32; 16];
    /// A matrix for figurin' out onscreen point locations...
    ONSCREEN_MATRIX: [f32; 16];
    /// A matrix for figurin' out onscreen point locations...
    MODELVIEW_MATRIX: [f32; 16];
    /// Enviromap mini matrix...
    ROTATE_ENVIRO_MATRIX: [f32; 6];
    /// The current camera rotation...
    CAMERA_ROTATION_XY: [u16; 2];
    /// The camera location
    CAMERA_XYZ: [f32; 3];
    /// The forward vector of the camera
    CAMERA_FORE_XYZ: [f32; 3];
    /// The location of the camera's target point (look at)
    TARGET_XYZ: [f32; 3];
    CLIP_EQUATION: [f64; 4];
    /// The alternate text...  Tool tips...
    MOUSE_TEXT: [u8; 256];
    /// Argument lists for basic functions
    /// The page animation
    PAGE_XY: [[f32; 54]; 32];
    MESSAGE_BUFFER: [[u8; 128]; 16];
    SELECT_XYZ: [[f32; 3]; 8192];
    SELECT_DATA: [Ptr; 8192];
    SELECT_CENTER_XYZ: [f32; 3];
    SELECT_OFFSET_XYZ: [f32; 3];
    COPY_VERTEX_XYZ: [[f32; 3]; 16384];
    COPY_TEX_VERTEX_XY: [[f32; 2]; 16384];
    COPY_TEX_VERTEX_NUMBER: [u16; 16384];
    COPY_TRIANGLE_VERTICES: [[[u16; 3]; 16384]; 4];
    COPY_TRIANGLE_TEX_VERTICES: [[[u16; 3]; 16384]; 4];
    NO_LINK: [u8; 8];
    LINKAGE_FILENAME: [u8; 16];
    GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ: [f32; 4];
    ROOM_SELECT_XYZ: [[f32; 3]; 8192];
    ROOM_SELECT_DATA: [Ptr; 8192];
    ROOM_COPY_VERTEX_XYZ: [[f32; 3]; 5000];
    ROOM_COPY_TRIANGLE_VERTEX: [[u16; 3]; 5000];
    ROOM_COPY_TRIANGLE_TEX_VERTEX_XY: [[[f32; 2]; 3]; 5000];
    MAP_ROOM_DATA: [[u8; 40]; 4000];
    TEXPOS_CORNER_XY: [[f32; 2]; 4];
    TEXPOS_NUMBER_XY: [[f32; 2]; 4];
    EMACS_BUFFER: [u8; 2048];
    EMACS_HORIZ: [u8; 74];
    EMACS_BAD: [u8; 13];
    /// The game data archive...
    SDF_PATH: [u8; 13];
    SYSTEM_FILE_NAME: [u8; 16];
    UNUSED_FILE_NAME: [u8; 16];
    FILE: [u8; 15];
    FILE_NAME: [u8; 13];
    FILE_NAME2: [u8; 9];
    /// Used as return on language failures...
    BAD_STRING: [u8; 4];
    BLACK: [u8; 4];
    BLUE: [u8; 4];
    BRONZE: [u8; 4];
    BROWN: [u8; 4];
    CURSOR_CLICK: [u8; 2];
    CURSOR_NORMAL: [u8; 2];
    CURSOR_TARGET: [u8; 2];
    CYAN: [u8; 4];
    DARK_GREEN: [u8; 4];
    DARK_RED: [u8; 4];
    DARK_YELLOW: [u8; 4];
    GOLD: [u8; 4];
    GREEN: [u8; 4];
    GREY: [u8; 4];
    INSTRUMENT_COLOR: [[u8; 4]; 8];
    LIGHT_GREEN: [u8; 4];
    LINE_COLOR: [u8; 4];
    MAGENTA: [u8; 4];
    MED_YELLOW: [u8; 4];
    RED: [u8; 4];
    SHADOW_COLOR: [u8; 4];
    WHITE: [u8; 4];
    WHITER: [u8; 4];
    YELLOW: [u8; 4];
    /// Full path of the last file that was looked for in the home folder
    HOME_PATH: [u8; 1024];
    TEXT_DEBUG: [u8; 6];
    TEXT_ERROR_NEED_AN_EVEN: [u8; 36];
    TEXT_NETWORK: [u8; 8];
    TEXT_PAGEANIM_DAT: [u8; 13];
    TEXT_SENDING_ROOM_UPDATE_PACKET: [u8; 41];
    /// Additional file data pointers; all earlier static addresses stay unchanged.
    SDF_FILE_DATA_PTRS_EXT: [Ptr; (SDF_FILE_CAPACITY - SDF_LEGACY_FILE_CAPACITY) as usize];
}

pub fn init_statics(mem: &mut Mem) {
    mem.set_str(SDF_EXTENSION, "BAD");
    mem.set_str(SDF_EXTENSION + 4, "TXT");
    mem.set_str(SDF_EXTENSION + 8, "JPG");
    mem.set_str(SDF_EXTENSION + 12, "OGG");
    mem.set_str(SDF_EXTENSION + 16, "RGB");
    mem.set_str(SDF_EXTENSION + 20, "RAW");
    mem.set_str(SDF_EXTENSION + 24, "SRF");
    mem.set_str(SDF_EXTENSION + 28, "MUS");
    mem.set_str(SDF_EXTENSION + 32, "DAT");
    mem.set_str(SDF_EXTENSION + 36, "SRC");
    mem.set_str(SDF_EXTENSION + 40, "RUN");
    mem.set_str(SDF_EXTENSION + 44, "PCX");
    mem.set_str(SDF_EXTENSION + 48, "LAN");
    mem.set_str(SDF_EXTENSION + 52, "DDD");
    mem.set_str(SDF_EXTENSION + 56, "RDY");
    mem.set_str(SDF_EXTENSION + 60, "TIL");
    mem[FADE_COLOR] = 255;
    mem[FADE_COLOR + 1] = 255;
    mem[FADE_COLOR + 2] = 255;
    mem[FADE_COLOR + 3] = 80;
    mem.set_u16(CAMERA_ROTATION_XY + 2, MIN_CAMERA_Y);
    mem.set_f64(CLIP_EQUATION + 16, 1.0);
    mem.set_str(BAD_STRING, "Bad");
    mem[GREEN + 1] = 255;
    mem[GREEN + 3] = 128;
    mem[WHITE] = 255;
    mem[WHITE + 1] = 255;
    mem[WHITE + 2] = 255;
    mem[WHITE + 3] = 80;
    mem[YELLOW] = 255;
    mem[YELLOW + 1] = 255;
    mem[YELLOW + 3] = 128;
    mem[LINE_COLOR + 3] = 128;
    mem[CURSOR_CLICK] = 10;
    mem[BLUE + 2] = 255;
    mem[BLUE + 3] = 128;
    mem[WHITER] = 255;
    mem[WHITER + 1] = 255;
    mem[WHITER + 2] = 255;
    mem[WHITER + 3] = 180;
    mem[CURSOR_NORMAL] = 9;
    mem[CURSOR_TARGET] = 178;
    mem[BROWN] = 84;
    mem[BROWN + 1] = 30;
    mem[BROWN + 2] = 9;
    mem[BROWN + 3] = 200;
    mem[MAGENTA] = 255;
    mem[MAGENTA + 2] = 255;
    mem[MAGENTA + 3] = 128;
    mem[LIGHT_GREEN] = 160;
    mem[LIGHT_GREEN + 1] = 255;
    mem[LIGHT_GREEN + 2] = 160;
    mem[LIGHT_GREEN + 3] = 128;
    mem[DARK_YELLOW] = 170;
    mem[DARK_YELLOW + 1] = 143;
    mem[DARK_YELLOW + 2] = 5;
    mem[DARK_YELLOW + 3] = 128;
    mem[MED_YELLOW] = 210;
    mem[MED_YELLOW + 1] = 200;
    mem[MED_YELLOW + 2] = 5;
    mem[MED_YELLOW + 3] = 128;
    mem[GREY] = 128;
    mem[GREY + 1] = 128;
    mem[GREY + 2] = 128;
    mem[GREY + 3] = 128;
    mem[GOLD] = 230;
    mem[GOLD + 1] = 198;
    mem[GOLD + 2] = 25;
    mem[GOLD + 3] = 128;
    mem[INSTRUMENT_COLOR] = 255;
    mem[INSTRUMENT_COLOR + 3] = 128;
    mem[INSTRUMENT_COLOR + 5] = 255;
    mem[INSTRUMENT_COLOR + 7] = 128;
    mem[INSTRUMENT_COLOR + 10] = 255;
    mem[INSTRUMENT_COLOR + 11] = 128;
    mem[INSTRUMENT_COLOR + 12] = 255;
    mem[INSTRUMENT_COLOR + 13] = 128;
    mem[INSTRUMENT_COLOR + 14] = 255;
    mem[INSTRUMENT_COLOR + 15] = 128;
    mem[INSTRUMENT_COLOR + 16] = 128;
    mem[INSTRUMENT_COLOR + 17] = 255;
    mem[INSTRUMENT_COLOR + 18] = 255;
    mem[INSTRUMENT_COLOR + 19] = 128;
    mem[INSTRUMENT_COLOR + 20] = 255;
    mem[INSTRUMENT_COLOR + 21] = 255;
    mem[INSTRUMENT_COLOR + 22] = 128;
    mem[INSTRUMENT_COLOR + 23] = 128;
    mem[INSTRUMENT_COLOR + 24] = 255;
    mem[INSTRUMENT_COLOR + 25] = 192;
    mem[INSTRUMENT_COLOR + 26] = 192;
    mem[INSTRUMENT_COLOR + 27] = 128;
    mem[INSTRUMENT_COLOR + 28] = 255;
    mem[INSTRUMENT_COLOR + 29] = 255;
    mem[INSTRUMENT_COLOR + 30] = 255;
    mem[INSTRUMENT_COLOR + 31] = 128;
    mem[BRONZE] = 244;
    mem[BRONZE + 1] = 180;
    mem[BRONZE + 2] = 119;
    mem[BRONZE + 3] = 128;
    mem[SHADOW_COLOR] = 255;
    mem[SHADOW_COLOR + 1] = 255;
    mem[SHADOW_COLOR + 2] = 255;
    mem[SHADOW_COLOR + 3] = 255;
    mem[DARK_GREEN + 1] = 70;
    mem[DARK_GREEN + 3] = 200;
    mem[DARK_RED] = 150;
    mem[DARK_RED + 3] = 128;
    mem[RED] = 255;
    mem[RED + 3] = 128;
    mem[CYAN + 1] = 255;
    mem[CYAN + 2] = 255;
    mem[CYAN + 3] = 128;
    mem[BLACK + 3] = 128;
    mem.set_f32(TEXPOS_CORNER_XY + 8, 1.0);
    mem.set_f32(TEXPOS_CORNER_XY + 16, 1.0);
    mem.set_f32(TEXPOS_CORNER_XY + 20, 1.0);
    mem.set_f32(TEXPOS_CORNER_XY + 28, 1.0);
    mem.set_f32(TEXPOS_NUMBER_XY + 4, 0.1875);
    mem.set_f32(TEXPOS_NUMBER_XY + 8, 1.0);
    mem.set_f32(TEXPOS_NUMBER_XY + 12, 0.1875);
    mem.set_f32(TEXPOS_NUMBER_XY + 16, 1.0);
    mem.set_f32(TEXPOS_NUMBER_XY + 20, 0.25);
    mem.set_f32(TEXPOS_NUMBER_XY + 28, 0.25);
    mem.set_str(NO_LINK, "NO LINK");
    mem.set_str(EMACS_HORIZ, "//-----------------------------------------------------------------------");
    mem.set_str(EMACS_BAD, "// !!!BAD!!!");
    mem.set_str(SDF_PATH, "datafile.sdf");
    mem.set_str(UNUSED_FILE_NAME, "-UNUSED-");
    mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ, 0.490);
    mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 4, -0.513);
    mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 8, -1.0);
    mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12, -20.0);
    mem.set_str(TEXT_DEBUG, "DEBUG");
    mem.set_str(TEXT_ERROR_NEED_AN_EVEN, "ERROR:  Need an even number to weld");
    mem.set_str(TEXT_NETWORK, "NETWORK");
    mem.set_str(TEXT_PAGEANIM_DAT, "PAGEANIM.DAT");
    mem.set_str(TEXT_SENDING_ROOM_UPDATE_PACKET, "Sending room update packet to remotes...");
}
