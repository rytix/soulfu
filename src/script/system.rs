// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the scripts ask for with `SystemSet()` and `SystemGet()`.
//!
//! Short things are done right here.  The others are with the rest of their subject, and what only
//! the editors use is in `editor/commands.rs`.

use crate::prelude::*;

pub const SYS_INVALID: i32 = 0;
pub const SYS_PLAYERDEVICE: i32 = 1;
pub const SYS_NUMJOYSTICK: i32 = 2;
pub const SYS_WINDOWSCALE: i32 = 3;
pub const SYS_KEYPRESSED: i32 = 4;
pub const SYS_KEYDOWN: i32 = 5;
pub const SYS_TOPWINDOW: i32 = 6;
pub const SYS_SFXVOLUME: i32 = 7;
pub const SYS_MUSICVOLUME: i32 = 8;
pub const SYS_MESSAGE: i32 = 9;
pub const SYS_USERLANGUAGE: i32 = 10;
pub const SYS_LANGUAGEFILE: i32 = 11;
pub const SYS_QUITGAME: i32 = 12;
pub const SYS_FILENAME: i32 = 13;
pub const SYS_FILESIZE: i32 = 14;
pub const SYS_FILEFTPFLAG: i32 = 15;
pub const SYS_FILECOUNT: i32 = 16;
pub const SYS_FILEFREE: i32 = 17;
pub const SYS_DEVTOOL: i32 = 18;
pub const SYS_CURSORDRAW: i32 = 19;
pub const SYS_CURSORPOS: i32 = 20;
pub const SYS_CURSORBUTTONDOWN: i32 = 21;
pub const SYS_MODELVIEW: i32 = 22;
pub const SYS_MODELMOVE: i32 = 23;
pub const SYS_MODELPLOP: i32 = 24;
pub const SYS_MODELSELECT: i32 = 25;
pub const SYS_MODELDELETE: i32 = 26;
pub const SYS_MODELPLOPTRIANGLE: i32 = 27;
pub const SYS_MODELDELETETRIANGLE: i32 = 28;
pub const SYS_MODELREGENERATE: i32 = 29;
pub const SYS_MODELPLOPJOINT: i32 = 30;
pub const SYS_MODELPLOPBONE: i32 = 31;
pub const SYS_MODELDELETEBONE: i32 = 32;
pub const SYS_MODELDELETEJOINT: i32 = 33;
pub const SYS_MODELJOINTSIZE: i32 = 34;
pub const SYS_MODELBONEID: i32 = 35;
pub const SYS_MODELCRUNCH: i32 = 36;
pub const SYS_MODELROTATEBONES: i32 = 37;
pub const SYS_MODELUNROTATEBONES: i32 = 38;
pub const SYS_MODELHIDE: i32 = 39;
pub const SYS_MODELTRIANGLELINES: i32 = 40;
pub const SYS_MODELCOPYPASTE: i32 = 41;
pub const SYS_MODELWELDVERTICES: i32 = 42;
pub const SYS_MODELWELDTEXVERTICES: i32 = 43;
pub const SYS_MODELFLIP: i32 = 44;
pub const SYS_MODELSCALE: i32 = 45;
pub const SYS_MODELTEXSCALE: i32 = 46;
pub const SYS_MODELANCHOR: i32 = 47;
pub const SYS_MODELTEXFLAGSALPHA: i32 = 48;
pub const SYS_MODELMAXFRAME: i32 = 49;
pub const SYS_MODELADDFRAME: i32 = 50;
pub const SYS_MODELFRAMEFLAGS: i32 = 51;
pub const SYS_MODELFRAMEACTIONNAME: i32 = 52;
pub const SYS_MODELACTIONSTART: i32 = 53;
pub const SYS_MODELADDBASEMODEL: i32 = 54;
pub const SYS_MODELFRAMEBASEMODEL: i32 = 55;
pub const SYS_MODELFRAMEOFFSETX: i32 = 56;
pub const SYS_MODELFRAMEOFFSETY: i32 = 57;
pub const SYS_MODELEXTERNALFILENAME: i32 = 58;
pub const SYS_MODELSHADOWTEXTURE: i32 = 59;
pub const SYS_MODELSHADOWALPHA: i32 = 60;
pub const SYS_MODELINTERPOLATE: i32 = 61;
pub const SYS_MODELCENTER: i32 = 62;
pub const SYS_MODELNUMTRIANGLE: i32 = 63;
pub const SYS_MODELNUMCARTOONLINE: i32 = 64;
pub const SYS_MODELSARELINKABLE: i32 = 65;
pub const SYS_MODELDETEXTURE: i32 = 66;
pub const SYS_MODELPLOPATSTRING: i32 = 67;
pub const SYS_MODELMARKFRAME: i32 = 68;
pub const SYS_MODELCOPYFRAME: i32 = 69;
pub const SYS_MODELAUTOSHADOW: i32 = 70;
pub const SYS_LASTKEYPRESSED: i32 = 71;
pub const SYS_WATERLAYERSACTIVE: i32 = 72;
pub const SYS_CARTOONMODE: i32 = 73;
pub const SYS_CURSORLASTPOS: i32 = 74;
pub const SYS_CURSORINOBJECT: i32 = 75;
pub const SYS_NUMKANJI: i32 = 76;
pub const SYS_NUMKANJITRIANGLE: i32 = 77;
pub const SYS_KANJICOPY: i32 = 78;
pub const SYS_KANJIPASTE: i32 = 79;
pub const SYS_KANJIDELETE: i32 = 80;
pub const SYS_CURSORSCREENPOS: i32 = 81;
pub const SYS_DAMAGEAMOUNT: i32 = 82;
pub const SYS_COLLISIONCHAR: i32 = 83;
pub const SYS_MAINVIDEOFRAME: i32 = 84;
pub const SYS_MAINGAMEFRAME: i32 = 85;
pub const SYS_MAINFRAMESKIP: i32 = 86;
pub const SYS_FINDDATASIZE: i32 = 87;
pub const SYS_BLOCKKEYBOARD: i32 = 88;
pub const SYS_BILLBOARDACTIVE: i32 = 89;
pub const SYS_ARCTANANGLE: i32 = 90;
pub const SYS_MAINSERVERLOCATED: i32 = 91;
pub const SYS_SHARDLIST: i32 = 92;
pub const SYS_SHARDLISTPING: i32 = 93;
pub const SYS_SHARDLISTPLAYERS: i32 = 94;
pub const SYS_VERSIONERROR: i32 = 95;
pub const SYS_JOINGAME: i32 = 96;
pub const SYS_STARTGAME: i32 = 97;
pub const SYS_LEAVEGAME: i32 = 98;
pub const SYS_NETWORKON: i32 = 99;
pub const SYS_MAINGAMEACTIVE: i32 = 100;
pub const SYS_NETWORKGAMEACTIVE: i32 = 101;
pub const SYS_TRYINGTOJOINGAME: i32 = 102;
pub const SYS_JOINPROGRESS: i32 = 103;
pub const SYS_GAMESEED: i32 = 104;
pub const SYS_LOCALPASSWORDCODE: i32 = 105;
pub const SYS_NUMNETWORKPLAYER: i32 = 106;
pub const SYS_NETWORKFINISHED: i32 = 107;
pub const SYS_SERVERSTATISTICS: i32 = 108;
pub const SYS_LOCALPLAYER: i32 = 109;
pub const SYS_SCREENSHAKE: i32 = 110;
pub const SYS_INCLUDEPASSWORD: i32 = 111;
pub const SYS_FPS: i32 = 112;
pub const SYS_RANDOMSEED: i32 = 113;
pub const SYS_MIPMAPACTIVE: i32 = 114;
pub const SYS_WATERTEXTURE: i32 = 115;
pub const SYS_PLAYERCONTROLHANDLED: i32 = 116;
pub const SYS_GLOBALSPAWN: i32 = 117;
pub const SYS_GLOBALATTACKSPIN: i32 = 118;
pub const SYS_GLOBALATTACKER: i32 = 119;
pub const SYS_DEBUGACTIVE: i32 = 120;
pub const SYS_CURRENTITEM: i32 = 121;
pub const SYS_DAMAGECOLOR: i32 = 122;
pub const SYS_ITEMREGISTRYCLEAR: i32 = 123;
pub const SYS_ITEMREGISTRYSCRIPT: i32 = 124;
pub const SYS_ITEMREGISTRYICON: i32 = 125;
pub const SYS_ITEMREGISTRYOVERLAY: i32 = 126;
pub const SYS_ITEMREGISTRYPRICE: i32 = 127;
pub const SYS_ITEMREGISTRYFLAGS: i32 = 128;
pub const SYS_ITEMREGISTRYNAME: i32 = 129;
pub const SYS_ITEMREGISTRYSTR: i32 = 130;
pub const SYS_ITEMREGISTRYDEX: i32 = 131;
pub const SYS_ITEMREGISTRYINT: i32 = 132;
pub const SYS_ITEMREGISTRYMANA: i32 = 133;
pub const SYS_ITEMREGISTRYAMMO: i32 = 134;
pub const SYS_WEAPONGRIP: i32 = 135;
pub const SYS_WEAPONMODELSETUP: i32 = 136;
pub const SYS_WEAPONEVENT: i32 = 137;
pub const SYS_WEAPONFRAMEEVENT: i32 = 138;
pub const SYS_WEAPONUNPRESSED: i32 = 139;
pub const SYS_CHARFASTFUNCTION: i32 = 140;
pub const SYS_FASTANDUGLY: i32 = 141;
pub const SYS_DEFENSERATING: i32 = 142;
pub const SYS_CLEARDEFENSERATING: i32 = 143;
pub const SYS_ITEMDEFENSERATING: i32 = 144;
pub const SYS_CURSORBUTTONPRESSED: i32 = 145;
pub const SYS_CAMERAANGLE: i32 = 146;
pub const SYS_STARTFADE: i32 = 147;
pub const SYS_MEMBUFFER: i32 = 148;
pub const SYS_ROOMUNCOMPRESS: i32 = 149;
pub const SYS_ROOMPLOPATSTRING: i32 = 150;
pub const SYS_ROOMSELECT: i32 = 151;
pub const SYS_ROOMPLOPVERTEX: i32 = 152;
pub const SYS_ROOMDELETEVERTEX: i32 = 153;
pub const SYS_ROOMWELDVERTICES: i32 = 154;
pub const SYS_ROOMCLEAREXTERIORWALL: i32 = 155;
pub const SYS_ROOMPLOPEXTERIORWALL: i32 = 156;
pub const SYS_ROOMEXTERIORWALLFLAGS: i32 = 157;
pub const SYS_ROOMPLOPWAYPOINT: i32 = 158;
pub const SYS_ROOMDELETEWAYPOINT: i32 = 159;
pub const SYS_ROOMLINKWAYPOINT: i32 = 160;
pub const SYS_ROOMUNLINKWAYPOINT: i32 = 161;
pub const SYS_ROOMDELETEBRIDGE: i32 = 162;
pub const SYS_ROOMPLOPTRIANGLE: i32 = 163;
pub const SYS_ROOMPLOPFAN: i32 = 164;
pub const SYS_ROOMDELETETRIANGLE: i32 = 165;
pub const SYS_ROOMGROUP: i32 = 166;
pub const SYS_ROOMOBJECT: i32 = 167;
pub const SYS_ROOMAUTOTEXTURE: i32 = 168;
pub const SYS_ROOMAUTOTRIM: i32 = 169;
pub const SYS_ROOMTEXTUREFLAGS: i32 = 170;
pub const SYS_ROOMHARDPLOPPER: i32 = 171;
pub const SYS_ROOMCOPYPASTE: i32 = 172;
pub const SYS_MOUSETEXT: i32 = 173;
pub const SYS_MOUSELASTOBJECT: i32 = 174;
pub const SYS_MOUSELASTITEM: i32 = 175;
pub const SYS_MOUSELASTSCRIPT: i32 = 176;
pub const SYS_BUMPABORT: i32 = 177;
pub const SYS_MODELAUTOVERTEX: i32 = 178;
pub const SYS_ITEMINDEX: i32 = 179;
pub const SYS_WEAPONREFRESHXYZ: i32 = 180;
pub const SYS_WEAPONREFRESHFLASH: i32 = 181;
pub const SYS_WEAPONREFRESHBONENAME: i32 = 182;
pub const SYS_FASTFUNCTION: i32 = 183;
pub const SYS_KEEPITEM: i32 = 184;
pub const SYS_MAKEINPUTACTIVE: i32 = 185;
pub const SYS_FREEPARTICLE: i32 = 186;
pub const SYS_GNOMIFYVECTOR: i32 = 187;
pub const SYS_GNOMIFYJOINT: i32 = 188;
pub const SYS_JOINTFROMVERTEX: i32 = 189;
pub const SYS_ROOMWATERLEVEL: i32 = 190;
pub const SYS_ROOMWATERTYPE: i32 = 191;
pub const SYS_MAPSIDENORMAL: i32 = 192;
pub const SYS_MESSAGESIZE: i32 = 193;
pub const SYS_LASTINPUTCURSORPOS: i32 = 194;
pub const SYS_MESSAGERESET: i32 = 195;
pub const SYS_FASTFUNCTIONFOUND: i32 = 196;
pub const SYS_INPUTACTIVE: i32 = 197;
pub const SYS_LOCALPLAYERINPUT: i32 = 198;
pub const SYS_ROOMMONSTERTYPE: i32 = 199;
pub const SYS_SANDTEXTURE: i32 = 200;
pub const SYS_ENCOUNTER: i32 = 201;
pub const SYS_FILESETFLAG: i32 = 202;
pub const SYS_ENCHANTCURSOR: i32 = 203;
pub const SYS_CHARACTERSCRIPTFILE: i32 = 204;
pub const SYS_PARTICLESCRIPTFILE: i32 = 205;
pub const SYS_FLIPPAN: i32 = 206;
pub const SYS_MAPCLEAR: i32 = 207;
pub const SYS_MAPROOM: i32 = 208;
pub const SYS_MAPAUTOMAPPRIME: i32 = 209;
pub const SYS_MAPAUTOMAPDRAW: i32 = 210;
pub const SYS_MAPOBJECTRECORD: i32 = 211;
pub const SYS_MAPOBJECTDEFEATED: i32 = 212;
pub const SYS_MAPDOOROPEN: i32 = 213;
pub const SYS_CAMERARESET: i32 = 214;
pub const SYS_LOCALPLAYERZ: i32 = 215;
pub const SYS_RESPAWNCHARACTER: i32 = 216;
pub const SYS_RESERVECHARACTER: i32 = 217;
pub const SYS_SWAPCHARACTERS: i32 = 218;
pub const SYS_LUCK: i32 = 219;
pub const SYS_ROOMTEXTURE: i32 = 220;
pub const SYS_DAMAGECHARACTER: i32 = 221;
pub const SYS_NETWORKSCRIPT: i32 = 222;
pub const SYS_ROOMMETALBOXITEM: i32 = 223;
pub const SYS_CAMERAZOOM: i32 = 224;
pub const SYS_CAMERASPIN: i32 = 225;
pub const SYS_ROOMRESTOCK: i32 = 226;
pub const SYS_SAVE: i32 = 227;
pub const SYS_LOAD: i32 = 228;
pub const SYS_SCREENPARAMS: i32 = 229;
pub const SYS_PAUSE: i32 = 230;
pub const SYS_MYSTIC: i32 = 231;
pub const SYS_ITEMSLOT: i32 = 232;
pub const SYS_ITEMFAMILY: i32 = 233;
pub const SYS_ITEMVARIANT: i32 = 234;
pub const SYS_PARTICLEMODEL: i32 = 235;
pub const SYS_WHEEL: i32 = 236;
pub const SYS_PULLGOODIES: i32 = 237;
pub const SYS_AIM: i32 = 238;
pub const SYS_BLESSING: i32 = 239;
pub const SYS_TAME: i32 = 240;
pub const SYS_CANTAME: i32 = 241;
pub const SYS_SHAPE: i32 = 242;
pub const SYS_MENU: i32 = 243;
pub const SYS_ITEMINFO: i32 = 244;
pub const SYS_BACKDROP: i32 = 245;
pub const SYS_VIEW: i32 = 246;
pub const SYS_SEETHROUGH: i32 = 247;
pub const SYS_HINTS: i32 = 248;
pub const SYS_FORESTQUEST: i32 = 249;
pub const SYS_SAVESETTINGS: i32 = 252;
pub const SYS_ARCANE: i32 = 253;
pub const SYS_AMMO: i32 = 250;
pub const SYS_ARENATRAINING: i32 = 254;
pub const SYS_DWARFSIEGE: i32 = 251;
pub const SYS_MODELCHECKHACK: i32 = 255;
// What to do with SYS_MODELSELECT and SYS_ROOMSELECT...
pub const SELECT_ALL: i32 = 0;
pub const SELECT_REMOVE: i32 = 1;
pub const SELECT_SWAP: i32 = 2;
pub const SELECT_INVERT: i32 = 3;
pub const SELECT_CONNECTED: i32 = 4;

impl Game {
    /// `SystemSet()`.  What the number, the sub number and the value are depends on the kind.  Returns
    /// false if the new value wasn't accepted.
    pub fn system_set(&mut self, kind: i32, number: i32, sub_number: i32, value: i32) -> bool {
        match kind {
            // The players and what they play with
            SYS_PLAYERDEVICE => return self.set_player_device(number, sub_number, value),
            SYS_LOCALPLAYER => {
                // value is the character controlled by that player...
                let player = (number & (MAX_LOCAL_PLAYER - 1)) as u32;
                self.mem.set_u16(LOCAL_PLAYER_CHARACTER + player * 2, value as u16);
                if value < MAX_CHARACTER as i32 {
                    self.object.main_character_reserve_on[value as usize] = 1;
                }
            }
            SYS_LOCALPLAYERINPUT => {
                // Turns local player input on or off temporarily...  Used for joystick inventory access...
                let player = (number & (MAX_LOCAL_PLAYER - 1)) as usize;
                self.input.player_device_controls_active[player] = value as u8;
            }
            SYS_CURSORDRAW => self.input.mouse_draw = value as u8,
            SYS_BLOCKKEYBOARD => self.input.global_block_keyboard_timer = value as u16,
            SYS_INPUTACTIVE => self.input.input_active = value as u8,
            SYS_LASTINPUTCURSORPOS => {
                // Funky thing to manually adjust the cursor position for an input window (for scrolling
                // typer-inner of message window)
                self.input.last_input_cursor_pos = value as i8 as i32;
            }
            SYS_MAKEINPUTACTIVE => {
                // Makes the last WindowInput the active one...
                self.input.last_input_object = self.script.current_object_data;
                self.input.last_input_item = self.script.current_object_item - 1;
                self.input.key_buffer_read = 0;
                self.input.key_buffer_write = 0;
            }

            // The game itself
            SYS_USERLANGUAGE => self.set_language(value),
            SYS_LANGUAGEFILE => {
                if number < LANGUAGE_MAX {
                    self.engine.language_file[number as usize] = value as u32;
                }
            }
            SYS_QUITGAME => self.engine.quitgame = value as u8,
            SYS_SAVESETTINGS => return self.persist_config(),
            SYS_STARTGAME => self.start_game(),
            SYS_NETWORKGAMEACTIVE if number==108 => return self.network_coop_submit_profile(sub_number,value as Ptr),
            SYS_NETWORKGAMEACTIVE if number>=100 => return self.network_coop_menu_set(number,value),
            SYS_LEAVEGAME => {
                self.network_reset_coop();
                self.arena_training = Default::default();
                // !!!BAD!!!
                // !!!BAD!!!  Should probably rework for network...
                // !!!BAD!!!
                self.engine.play_game_active = false;
                self.engine.main_game_active = false;
                self.engine.pause_active = 0;
            }
            SYS_PAUSE => self.engine.pause_active = value as u8,
            SYS_RANDOMSEED => self.random.next_random = value as u16,
            SYS_LUCK => self.script.global_luck_timer = value as u16,
            SYS_ARENATRAINING => return self.arena_transition(number, value),
            SYS_SAVE => self.save_game(number),
            SYS_LOAD => self.load_game(number),

            // Files
            SYS_FILEFTPFLAG => self.sdf_set_no_update(number, value != 0),
            SYS_FILESETFLAG => {
                // number is the file name string (like "WROOMER.SRC" or something)
                self.sdf_flag_set(number as u32, value as u8);
            }

            // Windows and messages
            SYS_WINDOWSCALE => self.script.script_window_scale = value as f32 / 600.0 + 6.0,
            SYS_TOPWINDOW => {
                // Delay window ordering effect until after all windows have been drawn...
                if number == 0 {
                    self.promote_current_window();
                } else {
                    self.object.demoted_window = Some(self.current_window().number());
                }
            }
            SYS_CURRENTITEM => {
                // Used to prevent conditional item problem in windows (click items get renumbered if
                // something like a button is only present sometimes, can be weird...)
                self.script.current_object_item = value as u16;
            }
            SYS_MOUSETEXT => self.mem.strcpy(MOUSE_TEXT, value as u32),
            SYS_MESSAGESIZE => self.message.line_size = value as u16,
            SYS_MESSAGERESET => self.message_reset(),

            // Sound
            SYS_SFXVOLUME => self.sound.effect_volume = value as u8,
            SYS_MUSICVOLUME => self.sound.music_volume = value as u8,
            SYS_FLIPPAN => {
                // TRUE if the left & right speakers are backwards...
                self.sound.flip_sides = value as u8 == 1;
            }

            // The screen and the camera
            SYS_CARTOONMODE => self.display.line_mode = value as u8,
            SYS_MIPMAPACTIVE => self.display.mip_map_active = value as u8 & 1,
            SYS_FASTANDUGLY => {
                // Turns on/off bilinear filtering and stuff...
                self.display.fast_and_ugly_active = value as u8;
            }
            SYS_SCREENSHAKE => self.shake_screen(sub_number, value),
            SYS_STARTFADE => self.start_fade_with_color(sub_number, value),
            SYS_CAMERARESET => {
                // Makes the camera recenter on the players...
                self.mem.set_floats(TARGET_XYZ, &[0.0, 0.0, 5.0]);
                self.display_camera_position(1, 0.0, 0.0);
            }
            SYS_CAMERAZOOM => {
                self.set_cameras_distance(value as f32);
            }
            SYS_CAMERASPIN => self.turn_cameras(value as u16),
            SYS_WATERLAYERSACTIVE => self.water.water_layers_active = value as u8,
            SYS_WATERTEXTURE => {
                // number is TRUE for shimmer, FALSE for water...  value is the RGB file
                if (0..MAX_WATER_FRAME as i32).contains(&sub_number) {
                    let texture = self.mem.u32(value as u32 + 2);
                    if number != 0 {
                        self.water.texture_shimmer[sub_number as usize] = texture;
                    } else {
                        self.water.texture_water[sub_number as usize] = texture;
                    }
                }
            }
            SYS_SANDTEXTURE => self.water.texture_sand = self.mem.u32(value as u32 + 2),

            // Characters and damage
            SYS_GLOBALSPAWN => self.set_global_spawn(sub_number, value),
            SYS_RESPAWNCHARACTER => {
                // Respawns the given character, if it was reserved...
                if (0..MAX_CHARACTER as i32).contains(&value)
                    && self.object.main_character_reserve_on[value as usize] != 0
                {
                    self.object.main_character_on[value as usize] = 1;
                }
            }
            SYS_RESERVECHARACTER => {
                // Makes a character able to be respawned...  number is TRUE to reserve the character,
                // FALSE to unreserve it...
                if (0..MAX_CHARACTER as i32).contains(&value) {
                    self.object.main_character_reserve_on[value as usize] = number as u8;
                }
            }
            SYS_SWAPCHARACTERS => self.character_swap(sub_number, value),
            SYS_BUMPABORT => {
                // Stops the hard coded collision stuff after a collision event...
                self.render.global_bump_abort = true;
            }
            SYS_GLOBALATTACKSPIN => self.damage.global_attack_spin = value as u16,
            SYS_GLOBALATTACKER => self.damage.global_attacker = value as u16,
            SYS_DAMAGECHARACTER => self.damage_character_by(value, number, sub_number),
            SYS_DEFENSERATING => {
                // Accumulates a global defense rating in one of several damage type categories...
                self.damage.global_defense_rating[(sub_number % MAX_DAMAGE_TYPE) as usize] += value as i8;
            }
            SYS_CLEARDEFENSERATING => self.damage.global_defense_rating = [0; MAX_DAMAGE_TYPE as usize],

            // Items
            SYS_ITEMSLOT => return self.put_item(number.wrapping_add(sub_number) as u32, value),
            SYS_ARCANE if sub_number == 20 || sub_number == 21 => {
                if self.current_character().is_some_and(|ch| ch.number() as i32 == number) && (15..=18).contains(&value)
                {
                    let spell = self.arcane_get(number, value);
                    if spell != 0 {
                        self.item_run_function(
                            spell as u16,
                            if sub_number == 20 { FAST_FUNCTION_EVENT } else { FAST_FUNCTION_UNPRESSED },
                        );
                    }
                }
            }
            SYS_ARCANE if sub_number == 23 => {
                return self
                    .current_character()
                    .is_some_and(|ch| ch.number() as i32 == number && self.arcane_action_input(ch, value as u8));
            }
            SYS_ARCANE => return self.arcane_set(number, sub_number, value),
            SYS_AMMO => return self.ammo_set(number, sub_number, value),
            SYS_ITEMFAMILY => self.item_join_family(number, sub_number, value),
            SYS_ITEMREGISTRYCLEAR => self.item.types.clear(),
            SYS_ITEMREGISTRYSCRIPT..=SYS_ITEMREGISTRYAMMO => self.item_registry_set(kind, number, value),
            SYS_ITEMINDEX => self.set_item_index(value),
            SYS_PARTICLEMODEL => self.particle_set_model(number as u32, value as u32),
            SYS_WHEEL => self.wheel_set(number, sub_number, value),
            SYS_AIM => self.aim_set(number, sub_number, value),
            SYS_BLESSING => self.blessing_set(number, sub_number, value),
            SYS_MYSTIC => self.mystic_set(number, sub_number, value),
            SYS_TAME => self.tame_set(number, sub_number, value),
            SYS_SHAPE => self.shape_set(number, sub_number, value),
            SYS_MENU => self.menu_set(number, value),
            SYS_ITEMINFO => self.item_info_set(number, value),
            SYS_BACKDROP => self.menu.has_backdrop = value != 0,
            SYS_VIEW => self.view_set(number, value),
            SYS_SEETHROUGH => self.see_through_set(number, value),
            SYS_HINTS => self.hints_set(number, sub_number, value),
            SYS_ENCOUNTER => self.encounter_set(number, sub_number, value),
            SYS_FORESTQUEST => return self.map.forest_quest.set_stage(number, value),
            SYS_DWARFSIEGE => {
                return if sub_number == 1 {
                    self.map.dwarf_siege.move_lift(value)
                } else if sub_number == 2 {
                    self.repair_dwarf_siege_loaded()
                } else if sub_number == 3 {
                    self.map.dwarf_siege.advance_warning(value)
                } else if sub_number == 4 {
                    self.map.dwarf_siege.move_victory(value)
                } else {
                    self.map.dwarf_siege.advance(value)
                }
            }
            SYS_PULLGOODIES => self.pull_goodies(number),
            SYS_KEEPITEM => self.script.global_keep_item = value,
            SYS_ITEMDEFENSERATING => self.item_run_function(value as u16, FAST_FUNCTION_DEFENSERATING),
            SYS_WEAPONGRIP => {
                // Sets the grip (left or right) for the weapon setup call (& weaponframeevent)...
                // value is MODEL_LEFT_FILE or MODEL_RIGHT_FILE or MODEL_LEFT2_FILE or MODEL_RIGHT2_FILE
                self.item.weapon_setup_grip = value as u16;
            }
            SYS_WEAPONMODELSETUP => self.weapon_model_setup(),
            SYS_WEAPONEVENT => self.item_run_function(self.weapon_in_grip(), FAST_FUNCTION_EVENT),
            SYS_WEAPONFRAMEEVENT => self.item_run_function(self.weapon_in_grip(), FAST_FUNCTION_FRAMEEVENT),
            SYS_WEAPONUNPRESSED => self.item_run_function(self.weapon_in_grip(), FAST_FUNCTION_UNPRESSED),
            SYS_WEAPONREFRESHXYZ => self.weapon_find_refresh_xyz(),
            SYS_WEAPONREFRESHFLASH => self.weapon_flash(number, sub_number, value),
            SYS_ENCHANTCURSOR => self.enchant_start(value as u32, number, sub_number),

            // Functions of other scripts
            SYS_CHARFASTFUNCTION => {
                // number is the character index, value is the FAST_FUNCTION_ number thing
                self.script.fast_function_found = 0;
                if (0..MAX_CHARACTER as i32).contains(&number) {
                    let script = self.object.main_character_script_start[number as usize];
                    self.look_for_function(script, value, Character::nth(number as u32).ptr());
                }
            }
            SYS_FASTFUNCTION => {
                // number is the object data (ie. self, target, etc.)
                // sub_number is the script file start (ie. "FILE:MAPGEN.RUN")
                // value is the FAST_FUNCTION_ number thing (ie. FAST_FUNCTION_SETUP)
                self.script.fast_function_found = 0;
                let (object, script) = (number as u32, sub_number as u32);
                if object != NULL && script != NULL {
                    self.look_for_function(script, value, object);
                }
            }
            SYS_FASTFUNCTIONFOUND => self.script.fast_function_found = value as u8,

            // The map and its rooms
            SYS_MAPCLEAR => self.map_clear(),
            SYS_MAPROOM => self.map_set(number, sub_number, value),
            SYS_MAPAUTOMAPPRIME => {
                // number and sub_number are the camera's x and y, value is the current level...
                self.map_automap_prime(number as f32, sub_number as f32, value as u8, 800.0);
            }
            SYS_MAPAUTOMAPDRAW => {
                // Draws all of the rooms for the automap...  Equivalent to calling Window3DRoom() many
                // times, so make sure camera location & everything are specified first...
                // The small one is without a turn, and has more marks
                if number == 0 {
                    self.map_automap_draw(self.display.map_side_xy, None);
                } else {
                    self.minimap_draw();
                }
            }
            SYS_MAPOBJECTRECORD => self.map_record_objects(),
            SYS_MAPOBJECTDEFEATED => {
                // value is the character to remove from map...  Usually not needed, unless it's to be
                // removed without poofing (or poof comes later)...
                if (0..MAX_CHARACTER as i32).contains(&value) {
                    let character = Character::nth(value as u32);
                    self.map_record_desert_boss_defeat(character);
                    self.mem[character.room_object()] = 255;
                }
            }
            SYS_MAPDOOROPEN => self.map_open_door(value),
            SYS_ROOMUNCOMPRESS => self.map_enter_room(number as u32, sub_number as u32, value),
            SYS_ROOMRESTOCK => self.map_restock_room(value),
            SYS_ROOMTEXTURE => self.room_set_texture(sub_number, value as u32, number != 0),

            // Nothing is left of these
            SYS_INVALID | SYS_JOINGAME | SYS_INCLUDEPASSWORD | SYS_CAMERAANGLE => {}
            SYS_PLAYERCONTROLHANDLED => log!("ERROR:  SYS_PLAYERCONTROLHANDLED Called..."),

            _ => self.editor_set(kind, number, sub_number, value),
        }
        true
    }

    /// `SystemGet()`.  What the number and the sub number are depends on the kind.  Some kinds return
    /// themselves when asked for something that doesn't exist.
    pub fn system_get(&mut self, kind: i32, number: i32, sub_number: i32) -> i32 {
        match kind {
            // The players and what they play with
            SYS_PLAYERDEVICE => self.player_device(number, sub_number).unwrap_or(kind),
            SYS_NUMJOYSTICK => self.input.num_joystick,
            SYS_LOCALPLAYER => {
                // Return value needn't be a valid character...
                let player = (number & (MAX_LOCAL_PLAYER - 1)) as u32;
                self.mem.u16(LOCAL_PLAYER_CHARACTER + player * 2) as i32
            }
            SYS_LOCALPLAYERINPUT => self.player_input(number, sub_number),
            SYS_KEYPRESSED if number < MAX_KEY as i32 && self.input.input_active == 0 => {
                self.input.window_key_pressed[number as usize] as i32
            }
            SYS_KEYDOWN if number < MAX_KEY as i32 && self.input.input_active == 0 => {
                self.input.key_down[number as usize] as i32
            }
            SYS_KEYPRESSED | SYS_KEYDOWN => 0,
            SYS_LASTKEYPRESSED => {
                let last = match number {
                    ..=0 => kind,
                    1 => self.input.last_key_pressed as i32,
                    _ => self.input.last_btn_pressed as i32,
                };
                self.input.last_btn_pressed = 0;
                self.input.last_key_pressed = 0;
                last
            }
            SYS_INPUTACTIVE => self.input.input_active as i32,

            // The mouse
            SYS_CURSORPOS => self.place_in_window(self.input.mouse_x, self.input.mouse_y, sub_number),
            SYS_CURSORLASTPOS => self.place_in_window(self.input.mouse_last_x, self.input.mouse_last_y, sub_number),
            SYS_CURSORSCREENPOS if sub_number == X as i32 => self.input.mouse_x as i32,
            SYS_CURSORSCREENPOS => self.input.mouse_y as i32,
            SYS_CURSORBUTTONDOWN => self.input.mouse_down[(sub_number & (MAX_MOUSE_BUTTON - 1)) as usize] as i32,
            SYS_CURSORBUTTONPRESSED => self.input.mouse_pressed[(sub_number & (MAX_MOUSE_BUTTON - 1)) as usize] as i32,
            SYS_CURSORINOBJECT => (self.input.mouse_last_object == self.script.current_object_data) as i32,
            SYS_MOUSELASTOBJECT => self.input.mouse_last_object as i32,
            SYS_MOUSELASTITEM => self.input.mouse_last_item as i32,
            SYS_MOUSELASTSCRIPT => match Window::from_ptr(self.input.mouse_last_object) {
                Some(win) => self.object.main_window_script_start[win.number() as usize] as i32,
                None => 0,
            },

            // The game itself
            SYS_USERLANGUAGE => self.engine.user_language as i32,
            SYS_STARTGAME => self.engine.play_game_active as i32,
            SYS_MAINGAMEACTIVE => self.engine.main_game_active as i32,
            SYS_PAUSE => self.engine.pause_active as i32,
            SYS_MAINVIDEOFRAME => self.engine.main_video_frame as i32,
            SYS_MAINGAMEFRAME => self.engine.main_game_frame as i32,
            SYS_MAINFRAMESKIP => self.engine.main_frame_skip as i32,
            SYS_FPS => self.common.main_timer_fps as i32,
            SYS_DEVTOOL => DEVTOOL as i32,
            SYS_DEBUGACTIVE if DEVTOOL => self.engine.debug_active as i32,
            SYS_DEBUGACTIVE => 0,
            SYS_RANDOMSEED => self.random.next_random as i32,
            SYS_GAMESEED => {
                // !!!BAD!!!
                // !!!BAD!!!  Stupid...  Change to map_seed...
                // !!!BAD!!!
                self.random.game_seed as i32
            }
            SYS_LUCK => self.script.global_luck_timer as i32,
            SYS_ARENATRAINING => i32::from(self.arena_training.active()),
            SYS_LOAD => self.save_exists(number) as i32,
            SYS_ARCTANANGLE => {
                // Return the arctangent angle of the given x, y coordinates
                // !!!BAD!!!
                // !!!BAD!!!  Better way of doin' this...
                // !!!BAD!!!
                ((atan2(-number as f32, sub_number as f32) + PI) * (180.0 / PI)) as i32
            }
            SYS_MEMBUFFER => match sub_number {
                ..=1 => self.common.mainbuffer as i32,
                2 => self.common.subbuffer as i32,
                3 => self.common.thirdbuffer as i32,
                4 => self.common.fourthbuffer as i32,
                _ => {
                    // !!!BAD!!!
                    // !!!BAD!!!
                    // !!!BAD!!!
                    log!("ERROR:  Membuffer MAPBUFFER requested...");
                    0
                }
            },

            // Files
            SYS_FILECOUNT => self.datafile.sdf_num_files,
            SYS_FILEFREE => self.datafile.sdf_extra_files,
            SYS_FILENAME => self.sdf_name_text(number) as i32,
            SYS_FILESIZE => self.sdf_size_text(number) as i32,
            SYS_FILEFTPFLAG => self.sdf_no_update(number) as i32,
            SYS_FINDDATASIZE => {
                // sub_number is the start of a file's data...
                self.sdf_size_by_data(sub_number as u32)
            }

            // Windows and messages
            SYS_WINDOWSCALE => ((self.script.script_window_scale - 6.0) * 600.0) as i32,
            SYS_TOPWINDOW => match self.object.main_used_window_count {
                0 => 0,
                count => {
                    let top = self.object.main_window_order[count as usize - 1];
                    (Window::nth(top as u32).ptr() == self.script.current_object_data) as i32
                }
            },
            SYS_MESSAGE => self.message_line(number) as i32,
            SYS_MESSAGESIZE => self.message.line_size as i32,

            // Sound
            SYS_SFXVOLUME => self.sound.effect_volume as i32,
            SYS_MUSICVOLUME => self.sound.music_volume as i32,

            // The screen and the camera
            SYS_SCREENPARAMS => match sub_number {
                // real resolution
                0 => self.display.screen_x,
                1 => self.display.screen_y,
                // virtual
                2 => self.display.virtual_x as i32,
                3 => self.display.virtual_y as i32,
                // higher precision
                4 => (self.display.virtual_x as f64 * 256.0) as i32,
                5 => (self.display.virtual_y as f64 * 256.0) as i32,
                _ => 0,
            },
            SYS_CAMERAZOOM => self.cameras_distance() as i32,
            SYS_CAMERASPIN => self.mem.u16(CAMERA_ROTATION_XY) as i32,
            SYS_LOCALPLAYERZ => {
                // Returns the z level that the camera is lookin' at...
                self.mem.f32(TARGET_XYZ + 8) as i32
            }
            SYS_MAPSIDENORMAL => {
                // Returns the vector components that tell which way the camera is facing...  Multiplied by
                // 100 to fit to int...  number is the axis...  sub_number is 0, or 1 more than a character
                // whose player may have another camera
                let player = self.character_player(sub_number - 1);
                let side = player.map_or(self.display.map_side_xy, |player| self.player_side(player));
                (side[(number & 1) as usize] * 100.0) as i32
            }

            // Models
            SYS_MODELMAXFRAME => self.mem.u16(number as u32 + 4) as i32,
            SYS_MODELFRAMEFLAGS => match self.get_start_of_frame(number as u32, sub_number as u16) {
                NULL => 0,
                frame => self.mem[frame + 1] as i32,
            },
            SYS_MODELFRAMEACTIONNAME => match self.get_start_of_frame(number as u32, sub_number as u16) {
                NULL => 0,
                frame => self.mem[frame] as i32,
            },
            SYS_MODELACTIONSTART => self.model_action_start(number as u32, sub_number & 255),

            // Characters, particles and damage
            SYS_RESERVECHARACTER if (0..MAX_CHARACTER as i32).contains(&number) => {
                self.object.main_character_reserve_on[number as usize] as i32
            }
            SYS_RESERVECHARACTER => 0,
            SYS_CHARACTERSCRIPTFILE => {
                let character = sub_number & (MAX_CHARACTER as i32 - 1);
                self.character_family_script(character as u16) as i32
            }
            SYS_PARTICLESCRIPTFILE => {
                let particle = sub_number & (MAX_PARTICLE as i32 - 1);
                self.object.main_particle_script_start[particle as usize] as i32
            }
            SYS_FREEPARTICLE => self.object.main_unused_particle_count as i32,
            SYS_COLLISIONCHAR => self.render.global_bump_char as i32,
            SYS_DAMAGEAMOUNT => self.damage.global_damage_amount as i32,
            SYS_DAMAGECOLOR => {
                // Returns the color of a specific damage type (for the little numbers that pop up)...
                let [r, g, b] = self.damage.damage_color_rgb[(sub_number % MAX_DAMAGE_TYPE) as usize];
                ((r as i32) << 16) + ((g as i32) << 8) + b as i32
            }
            SYS_GLOBALATTACKSPIN => self.damage.global_attack_spin as i32,
            SYS_GLOBALATTACKER => self.damage.global_attacker as i32,
            SYS_DEFENSERATING => {
                // Returns the accumulated amount for a given damage type...
                self.damage.global_defense_rating[(sub_number % MAX_DAMAGE_TYPE) as usize] as i32
            }

            // Items
            SYS_ITEMSLOT => self.item_at(number.wrapping_add(sub_number) as u32) as i32,
            SYS_ARCANE => self.arcane_get(number, sub_number),
            SYS_AMMO => self.ammo_get(number, sub_number),
            SYS_ITEMFAMILY => self.item.types.family(number) as i32,
            SYS_ITEMVARIANT => self.item.types.variant(number, sub_number) as i32,
            SYS_WHEEL => self.wheel_get(number, sub_number),
            SYS_AIM => self.aim_get(number, sub_number),
            SYS_BLESSING => self.blessing_get(number, sub_number),
            SYS_MYSTIC => self.mystic_get(number, sub_number),
            SYS_TAME => self.tame_get(number, sub_number),
            SYS_CANTAME => self.can_tame(number, sub_number) as i32,
            SYS_SHAPE => self.shape_get(number, sub_number),
            SYS_MENU => self.menu_get(number, sub_number),
            SYS_VIEW => self.view_get(number),
            SYS_HINTS => self.hints_get(number, sub_number),
            SYS_ENCOUNTER => self.encounter_get(),
            SYS_FORESTQUEST => self.map.forest_quest.stage(number),
            SYS_DWARFSIEGE => {
                if sub_number == 1 {
                    self.map.dwarf_siege.lift()
                } else if sub_number == 3 {
                    self.map.dwarf_siege.warning()
                } else if sub_number == 4 {
                    self.map.dwarf_siege.victory_clock()
                } else {
                    self.map.dwarf_siege.stage()
                }
            }
            SYS_ITEMINFO => self.item_info_get(number, sub_number),
            SYS_ITEMREGISTRYNAME => {
                // Runs the GetName() function for the given item type...
                self.item.global_item_index = number as u16;
                self.item_get_type_name(number as u16) as i32
            }
            SYS_ITEMREGISTRYSCRIPT..=SYS_ITEMREGISTRYAMMO => self.item_registry_get(kind, number),
            SYS_ITEMINDEX => self.item.global_item_index as i32,
            SYS_KEEPITEM => self.script.global_keep_item,
            SYS_WEAPONGRIP => self.item.weapon_setup_grip as i32,
            SYS_WEAPONREFRESHXYZ => {
                // Returns one of the XYZ coordinates we generated earlier...  Should only be called during
                // a weapon item's Refresh() function, and only after a set call to SYS_WEAPONREFRESHXYZ...
                // Return value is scaled by 1000...
                match self.item.weapon_refresh_xyz.get(sub_number as usize) {
                    Some(place) => (place * 1000.0) as i32,
                    None => 0,
                }
            }
            SYS_WEAPONREFRESHBONENAME => {
                // So you can tell which weapon slot you're dealing with...
                self.item.global_item_bone_name as i32
            }
            SYS_ENCHANTCURSOR => match sub_number {
                ENCHANT_CURSOR_TARGET => self.script.enchant_cursor_target as i32,
                ENCHANT_CURSOR_TARGET_ITEM => self.script.enchant_cursor_target_item as i32,
                _ => self.script.enchant_cursor_active as i32,
            },

            // Functions of other scripts
            SYS_FASTFUNCTIONFOUND => {
                // Returns TRUE if the last SYS_FASTFUNCTION or SYS_CHARFASTFUNCTION found a corresponding
                // script function to run...
                self.script.fast_function_found as i32
            }

            // The map and its rooms
            SYS_MAPROOM => self.map_get(number, sub_number).unwrap_or(kind),
            SYS_MAPDOOROPEN => self.map_door_is_open(sub_number) as i32,
            SYS_ROOMWATERLEVEL => {
                // Multiplied by 100 to fit to int...
                (self.room.room_water_level * 100.0) as i32
            }
            SYS_ROOMWATERTYPE => self.room.room_water_type as i32,
            SYS_ROOMMONSTERTYPE => {
                // sub_number is the subtype to poll (0-3)...  Used for CPORTAL and CRANDOM to get the proper
                // monster types...  Subtype refers to the portal's subtype...
                self.mem[self.common.roombuffer + (36 + (sub_number as u32 & 3))] as i32
            }
            SYS_ROOMMETALBOXITEM => self.room_box_item(),

            // The network
            SYS_NETWORKGAMEACTIVE if number>=100 => self.network_coop_menu_get(number),
            SYS_NETWORKON => self.network.is_on() as i32,
            SYS_NUMNETWORKPLAYER => self.network.remote_count() as i32,
            SYS_NETWORKSCRIPT => self.network.script_value(sub_number),
            SYS_VERSIONERROR => match sub_number {
                // What versions are required
                1 => self.network.required_executable_version as i32,
                2 => self.network.required_data_version as i32,
                // Do we have an error?
                _ => self.network.global_version_error as i32,
            },
            SYS_NETWORKFINISHED => 1,
            // !!!BAD!!!
            // !!!BAD!!!  Stupid...  The game over the network was never finished
            // !!!BAD!!!
            SYS_MAINSERVERLOCATED
            | SYS_SHARDLIST
            | SYS_SHARDLISTPING
            | SYS_SHARDLISTPLAYERS
            | SYS_NETWORKGAMEACTIVE
            | SYS_TRYINGTOJOINGAME
            | SYS_JOINPROGRESS
            | SYS_LOCALPASSWORDCODE
            | SYS_SERVERSTATISTICS => 0,

            SYS_INVALID => 1,
            _ => self.editor_get(kind, number, sub_number),
        }
    }

    /// Where something on the screen is in the current window, in hundredths of a letter.
    fn place_in_window(&self, x: f32, y: f32, axis: i32) -> i32 {
        let distance = if axis == X as i32 { x - self.script.script_window_x } else { y - self.script.script_window_y };
        if self.script.script_window_scale > 0.0 {
            (distance * 100.0 / self.script.script_window_scale) as i32
        } else {
            0
        }
    }

    /// The first frame of an action of a model, or 65535.  Without a model it's the one of the current object.
    fn model_action_start(&mut self, mut model: Ptr, action: i32) -> i32 {
        if action >= ACTION_MAX as i32 {
            return 65535;
        }
        if model == NULL {
            model = self.model_slot_get_ptr(self.current_object().model(0).ptr());
        }
        self.mem.u16(model + 6 + action as u32 * 2) as i32
    }

    /// Runs a function of a script, if the script has it: `fast_function_found` tells.
    fn look_for_function(&mut self, script: Ptr, function: i32, object: Ptr) {
        let function = function & 254;
        if function < MAX_FAST_FUNCTION << 1 {
            self.script.looking_for_fast_function = true;
            self.run_script_function(script, function as u32, object);
        }
    }
}
