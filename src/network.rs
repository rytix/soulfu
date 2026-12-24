// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

#![allow(dead_code)]
use crate::prelude::*;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};

pub const UDP_PORT: i32 = 17859; // Orangeville, PA
pub const TCPIP_PORT: i32 = 30628; // Colbert, GA
pub const LOCALHOST: i32 = 127 | 1 << 24;
pub const MAX_REMOTE: u16 = 1024; // Maximum number of network'd computers...
pub const MAIN_SERVER_NAME: &str = "FooFoo";
pub const MAX_PACKET_SIZE: i32 = 8192;
pub const PACKET_HEADER_SIZE: u16 = 3;
pub const PACKET_TYPE_CHAT: u8 = 0;
pub const PACKET_TYPE_I_AM_HERE: i32 = 1;
pub const PACKET_TYPE_ROOM_UPDATE: u8 = 2;
pub const PACKET_TYPE_I_WANNA_PLAY: i32 = 3;
pub const PACKET_TYPE_OKAY_YOU_CAN_PLAY: i32 = 4;
pub const NETWORK_ALL_REMOTES_IN_GAME: u8 = 0;
pub const NETWORK_ALL_REMOTES_IN_ROOM: u8 = 1;
pub const NETWORK_ALL_REMOTES_IN_NEARBY_ROOMS: i32 = 2;
pub const NETWORK_SERVER_VIA_TCPIP: i32 = 3;
pub const NETWORK_SCRIPT_NEWLY_SPAWNED: i32 = 0;
pub const NETWORK_SCRIPT_EXTRA_DATA: i32 = 1;
pub const NETWORK_SCRIPT_REMOTE_INDEX: i32 = 2;
pub const NETWORK_SCRIPT_NETLIST_INDEX: i32 = 3;
pub const NETWORK_SCRIPT_X: i32 = 4;
pub const NETWORK_SCRIPT_Y: i32 = 5;
pub const NETWORK_SCRIPT_Z: i32 = 6;
pub const NETWORK_SCRIPT_FACING: i32 = 7;
pub const NETWORK_SCRIPT_ACTION: i32 = 8;
pub const NETWORK_SCRIPT_TEAM: i32 = 9;
pub const NETWORK_SCRIPT_POISON: i32 = 10;
pub const NETWORK_SCRIPT_PETRIFY: i32 = 11;
pub const NETWORK_SCRIPT_ALPHA: i32 = 12;
pub const NETWORK_SCRIPT_DEFLECT: i32 = 13;
pub const NETWORK_SCRIPT_HASTE: i32 = 14;
pub const NETWORK_SCRIPT_OTHER_ENCHANT: i32 = 15;
pub const NETWORK_SCRIPT_EQLEFT: i32 = 16;
pub const NETWORK_SCRIPT_EQRIGHT: i32 = 17;
pub const NETWORK_SCRIPT_EQCOL01: i32 = 18;
pub const NETWORK_SCRIPT_EQCOL23: i32 = 19;
pub const NETWORK_SCRIPT_EQSPEC1: i32 = 20;
pub const NETWORK_SCRIPT_EQSPEC2: i32 = 21;
pub const NETWORK_SCRIPT_EQHELM: i32 = 22;
pub const NETWORK_SCRIPT_EQBODY: i32 = 23;
pub const NETWORK_SCRIPT_EQLEGS: i32 = 24;
pub const NETWORK_SCRIPT_CLASS: i32 = 25;
pub const NETWORK_SCRIPT_MOUNT_INDEX: i32 = 26;

pub struct NetworkState {
    /// Frames since I got a heartbeat from somebody...
    pub time_since_i_got_heartbeat: u32,
    /// Frames since I sent a heartbeat from somebody...
    pub time_since_i_sent_heartbeat: u32,
    pub network_on: u8,
    pub netlist: Ptr,
    pub local_address: u32,
    pub socket: Option<UdpSocket>,
    pub remote_address: [u32; 1024],
    pub remote_room_number: [u16; 1024],
    pub remote_is_neighbor: [u8; 1024],
    pub remote_on: [bool; 1024],
    pub num_remote: u16,
    pub packet_buffer: [u8; 8192],
    pub packet_length: u16,
    /// IP address the last packet came from...
    pub packet_sender: u32,
    pub packet_counter: u16,
    pub packet_readpos: u16,
    pub packet_seed: u8,
    pub packet_checksum: u8,
    pub global_version_error: bool,
    pub required_executable_version: u16,
    pub required_data_version: u16,
    pub network_script_newly_spawned: bool,
    pub network_script_extra_data: u8,
    pub network_script_remote_index: u8,
    pub network_script_netlist_index: u8,
    pub network_script_x: u16,
    pub network_script_y: u16,
    pub network_script_z: u8,
    pub network_script_facing: u8,
    pub network_script_action: u8,
    pub network_script_team: u8,
    pub network_script_poison: u8,
    pub network_script_petrify: u8,
    pub network_script_alpha: u8,
    pub network_script_deflect: u8,
    pub network_script_haste: u8,
    pub network_script_other_enchant: u8,
    pub network_script_eqleft: u8,
    pub network_script_eqright: u8,
    pub network_script_eqcol01: u8,
    /// high-data only
    pub network_script_eqcol23: u8,
    /// high-data only
    pub network_script_eqspec1: u8,
    /// high-data only
    pub network_script_eqspec2: u8,
    /// high-data only
    pub network_script_eqhelm: u8,
    /// high-data only
    pub network_script_eqbody: u8,
    /// high-data only
    pub network_script_eqlegs: u8,
    /// high-data only
    pub network_script_class: u8,
    /// high-data only
    pub network_script_mount_index: u16,
}

impl Default for NetworkState {
    fn default() -> Self {
        Self {
            time_since_i_got_heartbeat: 0,
            time_since_i_sent_heartbeat: 0,
            network_on: 0,
            netlist: NULL,
            local_address: 0,
            socket: None,
            remote_address: [0; 1024],
            remote_room_number: [0; 1024],
            remote_is_neighbor: [0; 1024],
            remote_on: [false; 1024],
            num_remote: 0,
            packet_buffer: [0; 8192],
            packet_length: 0,
            packet_sender: 0,
            packet_counter: 0,
            packet_readpos: 0,
            packet_seed: 0,
            packet_checksum: 0,
            global_version_error: false,
            required_executable_version: 65535,
            required_data_version: 65535,
            network_script_newly_spawned: false,
            network_script_extra_data: 0,
            network_script_remote_index: 0,
            network_script_netlist_index: 0,
            network_script_x: 0,
            network_script_y: 0,
            network_script_z: 0,
            network_script_facing: 0,
            network_script_action: 0,
            network_script_team: 0,
            network_script_poison: 0,
            network_script_petrify: 0,
            network_script_alpha: 0,
            network_script_deflect: 0,
            network_script_haste: 0,
            network_script_other_enchant: 0,
            network_script_eqleft: 0,
            network_script_eqright: 0,
            network_script_eqcol01: 0,
            network_script_eqcol23: 0,
            network_script_eqspec1: 0,
            network_script_eqspec2: 0,
            network_script_eqhelm: 0,
            network_script_eqbody: 0,
            network_script_eqlegs: 0,
            network_script_class: 0,
            network_script_mount_index: 0,
        }
    }
}

impl Game {
    /// This function clears the list of other network players...
    pub fn network_clear_remote_list(&mut self) {
        self.network.num_remote = 0;
        for i in 0..MAX_REMOTE {
            self.network.remote_on[i as usize] = false;
        }
    }

    pub fn network_delete_remote(&mut self, remote: u16) {
        if remote < MAX_REMOTE && self.network.remote_on[remote as usize] {
            self.network.remote_on[remote as usize] = false;
            self.network.num_remote -= 1;
        }
    }

    /// This function attempts to find the index of a character on the local computer, who is
    /// hosted on the given remote - with the given local index number on that remote...
    /// This lets me find something like character number 23 on Bob's computer, which is
    /// handled as character 42 on my computer...  It returns the index on my computer, or
    /// MAX_CHARACTER if a match can't be found...
    pub fn network_find_remote_character(&self, ip_address_of_remote: u32, local_index_on_remote: u8) -> u16 {
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                let ch = Character::nth(i as u32);
                if self.mem.get(ch.remote_address()) == ip_address_of_remote
                    && self.mem[ch.remote_number()] == local_index_on_remote
                {
                    return i;
                }
            }
        }
        MAX_CHARACTER
    }

    /// This function checks for incoming packets, and handles 'em all
    pub fn network_listen(&mut self) {
        let stack = self.mem.enter();
        let filename = self.mem.alloca(9); // [u8; 9]

        if self.network.network_on != 0 && self.network_receive() {
            // We've got a new packet...
            log!(
                "INFO:   Got a UDP packet...  Length = {}, Type = {}",
                self.network.packet_length,
                self.network.packet_buffer[0]
            );
            self.packet_decrypt();
            if self.packet_valid() {
                // Screen out any packets we accidentally sent to ourself...
                log!("INFO:     Checksum is okay...");
                if true {
                    self.network.packet_readpos = PACKET_HEADER_SIZE;
                    log!("INFO:     Packet isn't from local machine...");
                    if self.network.packet_buffer[0] == PACKET_TYPE_CHAT {
                        self.packet_read_unsigned_char(); // Speaker class
                        self.packet_read_string(run_string(0)); // Speaker name
                        self.packet_read_string(run_string(1)); // Message
                        self.message_add(run_string(1), run_string(0), true);
                    }
                    if self.network.packet_buffer[0] == PACKET_TYPE_ROOM_UPDATE {
                        let room_number = self.packet_read_unsigned_short(); // The room number this sender is in...
                        let seed = self.packet_read_unsigned_short(); // The map seed this sender is using...
                                                                      // !!!BAD!!!
                                                                      // !!!BAD!!!  Seed should be checked properly...
                                                                      // !!!BAD!!!
                        if room_number == self.map.map_current_room && seed == 0 && self.network.netlist != NULL {
                            // Start to kill off any of this host's characters...
                            for i in 0..MAX_CHARACTER {
                                if self.object.main_character_on[i as usize] != 0 {
                                    let ch = Character::nth(i as u32);
                                    if self.mem.get(ch.remote_address()) == self.network.packet_sender {
                                        self.mem[ch.hits()] = 0; // Give 'em 0 hits...
                                    }
                                }
                            }

                            self.packet_read_unsigned_char(); // The door flags for this room...
                            let mut num_char = self.packet_read_unsigned_char() as u16; // The number of characters in this packet...  (each character should have 11 or 19 bytes of data...)
                            let mut length = self.network.packet_length as i16 - self.network.packet_readpos as i16; // The number of bytes remaining...
                            while num_char > 0 && length >= 11 {
                                self.network.network_script_newly_spawned = false;
                                self.network.network_script_remote_index = self.packet_read_unsigned_char();
                                self.network.network_script_netlist_index = self.packet_read_unsigned_char();
                                self.network.network_script_z = self.packet_read_unsigned_char();
                                self.network.network_script_x = self.packet_read_unsigned_char() as u16;
                                self.network.network_script_y = self.packet_read_unsigned_char() as u16;
                                self.network.network_script_x |= ((self.network.network_script_z & 192) as u16) << 2;
                                self.network.network_script_y |= ((self.network.network_script_z & 48) as u16) << 4;
                                self.network.network_script_z &= 15;
                                self.network.network_script_facing = self.packet_read_unsigned_char();
                                self.network.network_script_action = self.packet_read_unsigned_char();
                                self.network.network_script_extra_data = self.network.network_script_action >> 7;
                                self.network.network_script_action &= 127;
                                self.network.network_script_team = self.packet_read_unsigned_char();
                                self.network.network_script_poison = self.network.network_script_team >> 5 & 1;
                                self.network.network_script_petrify = self.network.network_script_team >> 4 & 1;
                                self.network.network_script_alpha =
                                    if self.network.network_script_team & 8 != 0 { 64 } else { 255 };
                                self.network.network_script_deflect = self.network.network_script_team >> 2 & 1;
                                self.network.network_script_haste = self.network.network_script_team >> 1 & 1;
                                self.network.network_script_other_enchant = self.network.network_script_team & 1;
                                self.network.network_script_team >>= 6;
                                self.network.network_script_eqleft = self.packet_read_unsigned_char();
                                self.network.network_script_eqright = self.packet_read_unsigned_char();
                                self.network.network_script_eqcol01 = self.packet_read_unsigned_char();
                                if self.network.network_script_extra_data != 0 && length >= 19 {
                                    // We've got more data coming...
                                    self.network.network_script_eqcol23 = self.packet_read_unsigned_char();
                                    self.network.network_script_eqspec1 = self.packet_read_unsigned_char();
                                    self.network.network_script_eqspec2 = self.packet_read_unsigned_char();
                                    self.network.network_script_eqhelm = self.packet_read_unsigned_char();
                                    self.network.network_script_eqbody = self.packet_read_unsigned_char();
                                    self.network.network_script_eqlegs = self.packet_read_unsigned_char();
                                    self.network.network_script_class = self.packet_read_unsigned_char();
                                    self.network.network_script_mount_index = self.packet_read_unsigned_char() as u16;
                                    if self.network.network_script_mount_index
                                        != self.network.network_script_remote_index as u16
                                    {
                                        // Character is riding a mount...
                                        self.network.network_script_mount_index = self.network_find_remote_character(
                                            self.network.packet_sender,
                                            self.network.network_script_mount_index as u8,
                                        );
                                    } else {
                                        self.network.network_script_mount_index = MAX_CHARACTER;
                                    }
                                } else {
                                    // Script shouldn't ask for these, but just in case...
                                    self.network.network_script_eqcol23 = 0;
                                    self.network.network_script_eqspec1 = 0;
                                    self.network.network_script_eqspec2 = 0;
                                    self.network.network_script_eqhelm = 0;
                                    self.network.network_script_eqbody = 0;
                                    self.network.network_script_eqlegs = 0;
                                    self.network.network_script_class = 0;
                                    self.network.network_script_mount_index = MAX_CHARACTER;
                                }

                                // Okay, we've read all of the data for this character, now let's see if we need to spawn it...
                                let mut i = self.network_find_remote_character(
                                    self.network.packet_sender,
                                    self.network.network_script_remote_index,
                                );
                                let mut found = false;
                                if i < MAX_CHARACTER && self.object.main_character_on[i as usize] != 0 {
                                    // Looks like we've found the character...
                                    found = true;
                                }
                                if !found {
                                    // We didn't find this character - that means we'll have to try to spawn a new one of the appropriate type...
                                    let x = (self.network.network_script_x as f32 - 512.0) * 0.25;
                                    let y = (self.network.network_script_y as f32 - 512.0) * 0.25;
                                    let mut z = self.room_heightmap_height(self.common.roombuffer, x, y);
                                    z += self.network.network_script_z as f32 * 2.0;

                                    let mut script_file_start = self.network.netlist
                                        + ((self.network.network_script_netlist_index as u32) << 3);
                                    for i in 0..8u16 {
                                        self.mem[filename + i as u32] = self.mem[script_file_start + i as u32];
                                    }
                                    self.mem[filename + 8] = 0;
                                    i = MAX_CHARACTER;
                                    script_file_start = self.sdf_find_filetype(filename, SDF_FILE_IS_RUN);
                                    if script_file_start != NULL {
                                        script_file_start = self.sdf_index_get_data(script_file_start);
                                        let spawned = self.obj_spawn(CHARACTER, x, y, z, script_file_start, 65535);
                                        if let Some(ch) = Character::from_ptr(spawned) {
                                            self.network.network_script_newly_spawned = true;
                                            i = ch.number();
                                            self.mem.set(ch.remote_address(), self.network.packet_sender);
                                            self.mem[ch.remote_number()] = self.network.network_script_remote_index;
                                        }
                                    }
                                }
                                // Now let's do this again and give the character a script function call, so we can handle the network data more precisely...
                                if i < MAX_CHARACTER && self.object.main_character_on[i as usize] != 0 {
                                    let ch = Character::nth(i as u32);
                                    self.mem[ch.event()] = EVENT_NETWORK_UPDATE;
                                    self.fast_run_script(
                                        self.object.main_character_script_start[i as usize],
                                        FAST_FUNCTION_EVENT,
                                        ch.ptr(),
                                    );
                                }

                                num_char -= 1;
                                length = self.network.packet_length as i16 - self.network.packet_readpos as i16;
                            }

                            // Finish killing off any character whose hits haven't been reset...
                            for i in 0..MAX_CHARACTER {
                                if self.object.main_character_on[i as usize] != 0 {
                                    let ch = Character::nth(i as u32);
                                    if self.mem.get(ch.remote_address()) == self.network.packet_sender
                                        && self.mem[ch.hits()] == 0
                                    {
                                        self.mem[ch.event()] = EVENT_DAMAGED;
                                        self.damage.global_attacker = i;
                                        self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                                        self.fast_run_script(
                                            self.object.main_character_script_start[i as usize],
                                            FAST_FUNCTION_EVENT,
                                            ch.ptr(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        self.mem.leave(stack);
    }

    /// This function finds a character script filename in the NETLIST.DAT file...  So
    /// we don't have to send the whole thing over the network...  Returns 0 if it didn't
    /// find a match...
    pub fn network_find_script_index(&self, filename: Ptr) -> u8 {
        if self.network.netlist != NULL {
            let mut checkname = self.network.netlist + 8;
            let mut i: u16 = 1;
            while i < 256 {
                let mut found = true;
                let mut j: u16 = 0;
                while j < 8 {
                    if self.mem[checkname + j as u32] == self.mem[filename + j as u32] {
                        if self.mem[checkname + j as u32] == 0 {
                            return i as u8;
                        }
                    } else {
                        found = false;
                        j = 8;
                    }
                    j += 1;
                }
                if found {
                    return i as u8;
                }
                checkname += 8;
                i += 1;
            }
        }
        0
    }

    /// This function sends a chat message to all the players in the room (or if message starts with
    /// <ALL> it goes to all in the game)...
    pub fn network_send_chat(&mut self, speaker_class: u8, speaker_name: Ptr, mut message: Ptr) {
        let mut send_to_all = false;
        if message != NULL
            && self.mem[message] == b'<'
            && self.mem[message + 1] == b'A'
            && self.mem[message + 2] == b'L'
            && self.mem[message + 3] == b'L'
            && self.mem[message + 4] == b'>'
        {
            send_to_all = true;
            message += 5;
            if self.mem[message] == b' ' {
                message += 1;
            }
        }
        self.packet_begin(PACKET_TYPE_CHAT);
        self.packet_add_unsigned_char(speaker_class);
        self.packet_add_string(speaker_name);
        self.packet_add_string(message);
        self.packet_end();

        // Spit out the message on the local computer...
        self.message_add(message, speaker_name, true);

        if send_to_all {
            log!(
                "INFO:   Sending chat message {} to all in game from speaker {}",
                self.mem.str(message),
                self.mem.str(speaker_name)
            );
            self.network_send(NETWORK_ALL_REMOTES_IN_GAME);
        } else {
            log!(
                "INFO:   Sending chat message {} to all in room from speaker {}",
                self.mem.str(message),
                self.mem.str(speaker_name)
            );
            self.network_send(NETWORK_ALL_REMOTES_IN_ROOM);
        }
    }

    /// This function sends a room update packet to all the players in the room...
    /// The packet should include all characters that are hosted on the local machine...
    pub fn network_send_room_update(&mut self) {
        // Make sure we're in a valid room...
        if self.map.map_current_room < MAX_MAP_ROOM {
            // Count how many characters we need to send over network...
            let mut local_character_count: u16 = 0;
            for i in 0..MAX_CHARACTER {
                // Only need to send characters that are used...
                if self.object.main_character_on[i as usize] != 0 {
                    // Only need to send characters that are hosted locally...
                    let ch = Character::nth(i as u32);
                    if self.mem.get(ch.remote_address()) == 0 {
                        // Is this character's script in NETLIST.DAT?
                        if self.mem[ch.network_script()] != 0 {
                            // Looks like we've got one to send...
                            local_character_count += 1;
                        }
                    }
                }
            }

            if local_character_count > 255 {
                local_character_count = 255;
            }
            log!("INFO:   Sending room update packet to all in room ({} characters)", local_character_count);
            self.message_add(TEXT_SENDING_ROOM_UPDATE_PACKET, TEXT_NETWORK, false);

            self.packet_begin(PACKET_TYPE_ROOM_UPDATE);
            self.packet_add_unsigned_short(self.map.map_current_room);
            self.packet_add_unsigned_short(0); // !!!BAD!!!  map_seed
            self.packet_add_unsigned_char(self.mem[MAP_ROOM_DATA + self.map.map_current_room as u32 * 40 + 29]); // Door flags
            self.packet_add_unsigned_char(local_character_count as u8);
            let mut i: u16 = 0;
            while i < MAX_CHARACTER && local_character_count > 0 {
                let ch = Character::nth(i as u32);
                if self.object.main_character_on[i as usize] != 0
                    && self.mem.get(ch.remote_address()) == 0
                    && self.mem[ch.network_script()] != 0
                {
                    // This character is hosted on the local machine, so let's send it on over...
                    self.packet_add_unsigned_char(i as u8); // Local index number
                    self.packet_add_unsigned_char(self.mem[ch.network_script()]); // Script index (in NETLIST.DAT)
                    let x = (self.mem.get(ch.x()) * ROOM_HEIGHTMAP_PRECISION + 512.0) as i32 as u16 & 1023;
                    let y = (self.mem.get(ch.y()) * ROOM_HEIGHTMAP_PRECISION + 512.0) as i32 as u16 & 1023;
                    let mut fz = (self.mem.get(ch.z()) - self.mem.get(ch.floor_z())) * 0.5;
                    fz = fz.max(0.0).min(15.0);
                    let z = fz as i32 as u8;
                    let pmod = ((x >> 8) as u8) << 6 | ((y >> 8) as u8) << 4 | z;
                    self.packet_add_unsigned_char(pmod); // Position modifiers (top 2 bits for x) (mid 2 bits for y) (low 4 bits are z above floor)
                    self.packet_add_unsigned_char(x as u8); // X position (with modifier should range from 0-1023)
                    self.packet_add_unsigned_char(y as u8); // Y position (with modifier should range from 0-1023)
                    let mut facing = self.mem.get(ch.spin());
                    facing >>= 8;
                    self.packet_add_unsigned_char(facing as u8); // Facing (should range from 0-255)
                    let mut action = self.mem[ch.action()];
                    if self.mem.get(ch.flags()) & CHAR_FULL_NETWORK != 0 {
                        action |= 128;
                    }
                    let mount = self.mem.get(ch.mount());
                    if mount < MAX_CHARACTER {
                        action |= 128;
                    }
                    self.packet_add_unsigned_char(action); // Action (high bit used if extra character data is to be sent...)
                    let mut misc = self.mem[ch.team()] << 6;
                    if self.mem.get(ch.poison_timer()) > 0 {
                        misc |= 32;
                    }
                    if self.mem.get(ch.petrify_timer()) > 0 {
                        misc |= 16;
                    }
                    if self.mem[ch.alpha()] < 128 {
                        misc |= 8;
                    }
                    if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_DEFLECT != 0 {
                        misc |= 4;
                    }
                    if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_HASTE != 0 {
                        misc |= 2;
                    }
                    if self.mem[ch.enchant_flags()]
                        & (ENCHANT_FLAG_SUMMON_3 | ENCHANT_FLAG_LEVITATE | ENCHANT_FLAG_INVISIBLE | ENCHANT_FLAG_MORPH)
                        != 0
                    {
                        misc |= 1;
                    }
                    self.packet_add_unsigned_char(misc); // Miscellaneous (top 2 bits are team) (then 1 bit for poison) (then 1 bit for petrify) (then 1 bit for low alpha) (then 1 bit for enchant_deflect) (then 1 bit for enchant_haste) (then 1 bit if enchanted in any way other than deflect & haste)
                    self.packet_add_unsigned_char(self.mem[ch.weapon(0)]); // EqLeft
                    self.packet_add_unsigned_char(self.mem[ch.weapon(1)]); // EqRight
                    self.packet_add_unsigned_char(self.mem[ch.equip_colors(0)]); // EqCol01
                    if action & 128 != 0 {
                        // Character is a high-data character...  Extra character data is to be sent...
                        self.packet_add_unsigned_char(self.mem[ch.equip_colors(1)]); // EqCol23
                        self.packet_add_unsigned_char(self.mem[ch.weapon(2)]); // EqSpec1
                        self.packet_add_unsigned_char(self.mem[ch.weapon(3)]); // EqSpec2
                        self.packet_add_unsigned_char(self.mem[ch.helmet()]); // EqHelm
                        self.packet_add_unsigned_char(self.mem[ch.body_armor()]); // EqBody
                        self.packet_add_unsigned_char(self.mem[ch.leg_armor()]); // EqLegs
                        self.packet_add_unsigned_char(self.mem[ch.class()]); // Character class
                        if mount < MAX_CHARACTER {
                            self.packet_add_unsigned_char(mount as u8); // Local index number of mount
                        } else {
                            self.packet_add_unsigned_char(i as u8); // Mount is not valid, so send our own local index number again (since we're obviously not riding ourself)
                        }
                    }
                    local_character_count -= 1;
                }
                i += 1;
            }
            self.packet_end();

            self.network_send(NETWORK_ALL_REMOTES_IN_ROOM);
        }
    }
}

// ---- packets
//
// packet_buffer[0] is the packet type, [1] is the random seed and [2] is the checksum.

impl Game {
    pub fn packet_begin(&mut self, packet_type: u8) {
        self.network.packet_length = PACKET_HEADER_SIZE;
        self.network.packet_buffer[0] = packet_type;
        self.network.packet_buffer[1] = 0;
        self.network.packet_buffer[2] = 0;
    }

    pub fn packet_add_unsigned_char(&mut self, number: u8) {
        self.network.packet_buffer[self.network.packet_length as usize] = number;
        self.network.packet_length += 1;
    }

    pub fn packet_add_unsigned_short(&mut self, number: u16) {
        self.packet_add_unsigned_char((number >> 8) as u8);
        self.packet_add_unsigned_char(number as u8);
    }

    pub fn packet_add_string(&mut self, string: Ptr) {
        for c in self.mem.cstr(string).to_vec() {
            self.packet_add_unsigned_char(c);
        }
        self.packet_add_unsigned_char(0);
    }

    pub fn packet_read_unsigned_char(&mut self) -> u8 {
        let number = self.network.packet_buffer.get(self.network.packet_readpos as usize).copied().unwrap_or(0);
        self.network.packet_readpos += 1;
        number
    }

    pub fn packet_read_unsigned_short(&mut self) -> u16 {
        (self.packet_read_unsigned_char() as u16) << 8 | self.packet_read_unsigned_char() as u16
    }

    pub fn packet_read_string(&mut self, string: Ptr) {
        let mut length = 0;
        while length < 250 {
            let c = self.packet_read_unsigned_char();
            if c == 0 {
                break;
            }
            self.mem[string + length] = c;
            length += 1;
        }
        self.mem[string + length] = 0;
    }

    fn packet_key(&self, position: usize) -> u8 {
        let entry = (self.network.packet_seed as u16 + 2173).wrapping_sub(position as u16) & self.random.and_random;
        self.mem[self.random.random_table + entry as u32]
    }

    fn calculate_packet_checksum(&mut self) {
        let data =
            &self.network.packet_buffer[PACKET_HEADER_SIZE as usize..(self.network.packet_length as usize).max(3)];
        self.network.packet_checksum = data.iter().fold(0, |sum: u8, c| sum.wrapping_add(*c));
    }

    pub fn packet_valid(&mut self) -> bool {
        self.calculate_packet_checksum();
        self.network.packet_buffer[2] == self.network.packet_checksum
    }

    /// Finishes and encrypts a packet...
    pub fn packet_end(&mut self) {
        self.calculate_packet_checksum();
        self.network.packet_buffer[2] = self.network.packet_checksum;
        self.network.packet_seed = self.random_number();
        self.network.packet_buffer[1] = self.network.packet_seed;
        for i in PACKET_HEADER_SIZE as usize..self.network.packet_length as usize {
            self.network.packet_buffer[i] += self.packet_key(i);
        }
    }

    pub fn packet_decrypt(&mut self) {
        self.network.packet_seed = self.network.packet_buffer[1];
        for i in PACKET_HEADER_SIZE as usize..self.network.packet_length as usize {
            self.network.packet_buffer[i] -= self.packet_key(i);
        }
    }
}

// ---- sockets

/// Addresses are kept as 32 bit integers with the first octet in the lowest byte, because the
/// character data stores them that way.
fn to_address(ip: Ipv4Addr) -> u32 {
    u32::from_le_bytes(ip.octets())
}

fn from_address(address: u32) -> Ipv4Addr {
    Ipv4Addr::from(address.to_le_bytes())
}

fn resolve(host: &str) -> Option<Ipv4Addr> {
    (host, UDP_PORT as u16).to_socket_addrs().ok()?.find_map(|address| match address.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    })
}

impl Game {
    /// This function adds a new network player by either address ("192.168.0.12") or
    /// name...  Returns TRUE if it worked (usually does)...
    pub fn network_add_remote(&mut self, remote_name: &str) -> bool {
        log!("INFO:   Trying to add {remote_name} as a new remote...");
        let Some(ip) = resolve(remote_name) else {
            log!("ERROR:  Couldn't find the IP address...  Oh, well...");
            return false;
        };
        log!("INFO:   Found IP...  It's {ip}");
        let address = to_address(ip);
        let network = &mut self.network;
        if let Some(i) =
            (0..MAX_REMOTE as usize).find(|i| network.remote_on[*i] && network.remote_address[*i] == address)
        {
            log!("ERROR:  That IP address is already used by remote {i}...");
            return false;
        }
        let Some(i) = network.remote_on.iter().position(|on| !*on) else {
            log!("ERROR:  Too many remotes all ready...  Oh, well...");
            return false;
        };
        log!("INFO:   Added new remote as remote number {i}");
        network.remote_address[i] = address;
        network.remote_on[i] = true;
        network.remote_room_number[i] = 65535;
        network.remote_is_neighbor[i] = 0;
        network.num_remote += 1;
        true
    }

    /// This function initializes all the networking stuff.  Returns TRUE if networking is
    /// available, FALSE if not.
    pub fn network_setup(&mut self) -> bool {
        self.network.network_on = 0;
        log!("INFO:   ------------------------------------------");
        log!("INFO:   Looking for NETLIST.DAT...");
        let index = self.sdf_find_filetype("NETLIST", SDF_FILE_IS_DAT);
        self.network.netlist = NULL;
        if index != NULL {
            self.network.netlist = self.sdf_index_get_data(index);
            log!("INFO:   Found NETLIST.DAT...");
        }
        self.network_clear_remote_list();
        log!("INFO:   Trying to open up port {UDP_PORT} for UDP networking...");
        let socket =
            UdpSocket::bind((Ipv4Addr::UNSPECIFIED, UDP_PORT as u16)).and_then(|s| s.set_nonblocking(true).map(|_| s));
        match socket {
            Ok(socket) => {
                self.network.socket = Some(socket);
                self.network.network_on = 1;
                log!("INFO:   Network started okay!");
            }
            Err(e) => log!("ERROR:  Network failed!  {e}"),
        }
        log!("INFO:   ------------------------------------------");
        self.network.network_on != 0
    }

    /// Reads one waiting packet, if there is one...
    fn network_receive(&mut self) -> bool {
        let Some(socket) = &self.network.socket else { return false };
        match socket.recv_from(&mut self.network.packet_buffer) {
            Ok((length, SocketAddr::V4(from))) if length >= PACKET_HEADER_SIZE as usize => {
                self.network.packet_length = length as u16;
                self.network.packet_sender = to_address(*from.ip());
                true
            }
            _ => false,
        }
    }

    /// This function sends a packet to the specified computers...
    pub fn network_send(&mut self, send_code: u8) {
        log!("INFO:   network_send() called");
        let Some(socket) = &self.network.socket else { return };
        if send_code == NETWORK_SERVER_VIA_TCPIP as u8 {
            return;
        }
        for i in 0..MAX_REMOTE as usize {
            // Room updates go to everybody for now, since nobody tells us which room they're in...
            let nearby = send_code != NETWORK_ALL_REMOTES_IN_NEARBY_ROOMS as u8
                || self.network.remote_is_neighbor[i] != 0
                || self.network.remote_room_number[i] == self.map.map_current_room;
            if self.network.remote_on[i] && nearby {
                let ip = from_address(self.network.remote_address[i]);
                log!("INFO:     Sending to remote {i} ({ip})");
                let packet = &self.network.packet_buffer[..self.network.packet_length as usize];
                if let Err(e) = socket.send_to(packet, (ip, UDP_PORT as u16)) {
                    log!("INFO:     Got error...  {e}");
                }
            }
        }
    }
}

impl NetworkState {
    /// Something about the character that came over the network, for its script.
    pub fn script_value(&self, what: i32) -> i32 {
        match what {
            NETWORK_SCRIPT_NEWLY_SPAWNED => self.network_script_newly_spawned as i32,
            NETWORK_SCRIPT_EXTRA_DATA => self.network_script_extra_data as i32,
            NETWORK_SCRIPT_REMOTE_INDEX => self.network_script_remote_index as i32,
            NETWORK_SCRIPT_NETLIST_INDEX => self.network_script_netlist_index as i32,
            NETWORK_SCRIPT_X => self.network_script_x as i32,
            NETWORK_SCRIPT_Y => self.network_script_y as i32,
            NETWORK_SCRIPT_Z => self.network_script_z as i32,
            NETWORK_SCRIPT_FACING => self.network_script_facing as i32,
            NETWORK_SCRIPT_ACTION => self.network_script_action as i32,
            NETWORK_SCRIPT_TEAM => self.network_script_team as i32,
            NETWORK_SCRIPT_POISON => self.network_script_poison as i32,
            NETWORK_SCRIPT_PETRIFY => self.network_script_petrify as i32,
            NETWORK_SCRIPT_ALPHA => self.network_script_alpha as i32,
            NETWORK_SCRIPT_DEFLECT => self.network_script_deflect as i32,
            NETWORK_SCRIPT_HASTE => self.network_script_haste as i32,
            NETWORK_SCRIPT_OTHER_ENCHANT => self.network_script_other_enchant as i32,
            NETWORK_SCRIPT_EQLEFT => self.network_script_eqleft as i32,
            NETWORK_SCRIPT_EQRIGHT => self.network_script_eqright as i32,
            NETWORK_SCRIPT_EQCOL01 => self.network_script_eqcol01 as i32,
            NETWORK_SCRIPT_EQCOL23 => self.network_script_eqcol23 as i32,
            NETWORK_SCRIPT_EQSPEC1 => self.network_script_eqspec1 as i32,
            NETWORK_SCRIPT_EQSPEC2 => self.network_script_eqspec2 as i32,
            NETWORK_SCRIPT_EQHELM => self.network_script_eqhelm as i32,
            NETWORK_SCRIPT_EQBODY => self.network_script_eqbody as i32,
            NETWORK_SCRIPT_EQLEGS => self.network_script_eqlegs as i32,
            NETWORK_SCRIPT_CLASS => self.network_script_class as i32,
            NETWORK_SCRIPT_MOUNT_INDEX => self.network_script_mount_index as i32,
            _ => 0,
        }
    }
}
