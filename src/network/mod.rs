// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Playing with other computers.
//!
//! Every computer tells the others about its own characters in the room, and shows the ones that they tell it
//! about.  This was never finished: the original game doesn't turn the network on, and this one doesn't
//! either.  What's missing is to call [`Game::network_setup`] at the start, [`Game::network_add_remote`] for each
//! computer, [`Game::network_listen`] every frame, and [`Game::network_send_room_update`] from time to time.

/// The line to the other computers
mod connection;
/// The format of what is sent
mod packet;
/// What is sent about a character
mod update;
mod remote_control;
mod native_intent;
mod coop_bag;
mod coop_shop;
mod guest_bag_ui;
mod guest_camera;mod guest_ability_ui;mod coop_audio;
mod coop_stream;
mod private_lobby;
mod secure_lobby;
mod coop_worker;
mod coop_runtime;
mod lobby_worker;
mod compact_invite;
mod direct_endpoint;
mod p2p_transport;
mod invite_clipboard;
mod coop_menu;
mod entity_ids;
mod world_frame_r8;

#[cfg(test)]
mod online_offline_r2;
#[cfg(test)]
mod online_native_tests;
#[cfg(test)]
mod online_native_combat_tests_r3;
#[cfg(test)]
mod online_offline_r4;
#[cfg(test)]
mod online_native_wire_movement_r4;
#[cfg(test)]
mod online_native_wire_combat_r4;
#[cfg(test)]
mod campaign_sync_r7;

use crate::prelude::*;
use connection::{find_computer, Connection};
use packet::{PacketReader, PacketWriter};
use std::net::{Ipv4Addr, SocketAddrV4};
use update::{CharacterUpdate, Equipment};

const PORT: u16 = 17859; // Orangeville, PA
const MAX_REMOTE: usize = 1024;
/// Scripts have a number of 1 byte in NETLIST.DAT
const MAX_SCRIPT: usize = 256;

// What scripts can ask about the character that came over the network
const NETWORK_SCRIPT_NEWLY_SPAWNED: i32 = 0;
const NETWORK_SCRIPT_EXTRA_DATA: i32 = 1;
const NETWORK_SCRIPT_REMOTE_INDEX: i32 = 2;
const NETWORK_SCRIPT_NETLIST_INDEX: i32 = 3;
const NETWORK_SCRIPT_X: i32 = 4;
const NETWORK_SCRIPT_Y: i32 = 5;
const NETWORK_SCRIPT_Z: i32 = 6;
const NETWORK_SCRIPT_FACING: i32 = 7;
const NETWORK_SCRIPT_ACTION: i32 = 8;
const NETWORK_SCRIPT_TEAM: i32 = 9;
const NETWORK_SCRIPT_POISON: i32 = 10;
const NETWORK_SCRIPT_PETRIFY: i32 = 11;
const NETWORK_SCRIPT_ALPHA: i32 = 12;
const NETWORK_SCRIPT_DEFLECT: i32 = 13;
const NETWORK_SCRIPT_HASTE: i32 = 14;
const NETWORK_SCRIPT_OTHER_ENCHANT: i32 = 15;
const NETWORK_SCRIPT_EQLEFT: i32 = 16;
const NETWORK_SCRIPT_EQRIGHT: i32 = 17;
const NETWORK_SCRIPT_EQCOL01: i32 = 18;
const NETWORK_SCRIPT_EQCOL23: i32 = 19;
const NETWORK_SCRIPT_EQSPEC1: i32 = 20;
const NETWORK_SCRIPT_EQSPEC2: i32 = 21;
const NETWORK_SCRIPT_EQHELM: i32 = 22;
const NETWORK_SCRIPT_EQBODY: i32 = 23;
const NETWORK_SCRIPT_EQLEGS: i32 = 24;
const NETWORK_SCRIPT_CLASS: i32 = 25;
const NETWORK_SCRIPT_MOUNT_INDEX: i32 = 26;

pub struct NetworkState {
    remote_slots: [Option<remote_control::RemoteSlot>; 4],
    room_revision: u64,
    // Native room-relative yaw; pitch and zoom are the initial host reference.
    camera_reference: [u16;3],
    entity_ids: Option<Box<entity_ids::EntityIds>>,
    world_outbox: Option<world_frame_r8::WorldOutbox>,
    guest_projection: Option<world_frame_r8::Projection>,
    guest_camera:guest_camera::GuestCamera,
    guest_bag:guest_bag_ui::GuestBagUi,
    remote_shop:Option<coop_shop::RemoteShop>,audio:coop_audio::HostAudio,
    input_gates: [Option<native_intent::InputGate>;4],
    guest_input_sequence:u64,
    guest_intent:Option<native_intent::NativeIntent>,
    host_peer:Option<coop_runtime::HostPeer>,
    guest_worker:Option<coop_worker::GuestWorker>,
    host_lobby:Option<lobby_worker::LobbyAcceptor>,
    pending_join:Option<lobby_worker::PendingJoin>,
    accepted_peer:Option<(private_lobby::AuthenticatedPeer,u64)>,
    lobby_error:bool,
    menu:coop_menu::MenuSession,
    /// None while the network is off
    connection: Option<Connection>,
    /// The other computers
    remotes: Vec<Ipv4Addr>,
    /// NETLIST.DAT has the names of the scripts of all characters that can go over the network
    script_names: Vec<[u8; 8]>,
    /// The character that is coming over the network
    update: CharacterUpdate,
    /// It wasn't here before
    is_new: bool,
    /// Number of the character that it rides on, in this computer
    mount: u16,
    pub global_version_error: bool,
    pub required_executable_version: u16,
    pub required_data_version: u16,
}

impl Default for NetworkState {
    fn default() -> Self {
        Self {
            connection: None,
            remote_slots: [None; 4],
            room_revision: 0,
            camera_reference: [32000, MIN_CAMERA_Y, 3000],
            entity_ids: None,
            world_outbox: None,
            guest_projection: None,
            guest_camera:guest_camera::GuestCamera::default(),
            guest_bag:guest_bag_ui::GuestBagUi::default(),
            remote_shop:None,audio:coop_audio::HostAudio::default(),
            input_gates:[None;4],
            guest_input_sequence:0,
            guest_intent:None,
            host_peer:None,
            guest_worker:None,
            host_lobby:None,
            pending_join:None,
            accepted_peer:None,
            lobby_error:false,
            menu:coop_menu::MenuSession::default(),
            remotes: vec![],
            script_names: vec![],
            update: CharacterUpdate::default(),
            is_new: false,
            mount: MAX_CHARACTER,
            global_version_error: false,
            required_executable_version: 65535,
            required_data_version: 65535,
        }
    }
}

impl NetworkState {
    pub(crate) fn has_remote_slot(&self, player: usize) -> bool {
        self.remote_slots.get(player).is_some_and(Option::is_some)
    }
    pub fn is_on(&self) -> bool {
        self.connection.is_some()
    }

    pub fn remote_count(&self) -> usize {
        self.remotes.len()
    }

    /// The number of a script in NETLIST.DAT, or 0 if it isn't there.  The first name doesn't count.
    pub fn script_number(&self, name: &[u8]) -> u8 {
        let mut names = self.script_names.iter().take(MAX_SCRIPT).skip(1);
        names.position(|other| until_0(other) == until_0(name)).map_or(0, |i| i as u8 + 1)
    }

    fn script_name(&self, number: u8) -> &[u8] {
        self.script_names.get(number as usize).map_or(&[], |name| until_0(name))
    }

    /// Something about the character that came over the network, for its script.
    pub fn script_value(&self, what: i32) -> i32 {
        let update = &self.update;
        let equipment = |value: fn(&Equipment) -> u8| update.equipment.as_ref().map_or(0, value) as i32;
        match what {
            NETWORK_SCRIPT_NEWLY_SPAWNED => self.is_new as i32,
            NETWORK_SCRIPT_EXTRA_DATA => update.equipment.is_some() as i32,
            NETWORK_SCRIPT_REMOTE_INDEX => update.number as i32,
            NETWORK_SCRIPT_NETLIST_INDEX => update.script as i32,
            NETWORK_SCRIPT_X => update.x as i32,
            NETWORK_SCRIPT_Y => update.y as i32,
            NETWORK_SCRIPT_Z => update.z as i32,
            NETWORK_SCRIPT_FACING => update.facing as i32,
            NETWORK_SCRIPT_ACTION => update.action as i32,
            NETWORK_SCRIPT_TEAM => update.team as i32,
            NETWORK_SCRIPT_POISON => update.is_poisoned as i32,
            NETWORK_SCRIPT_PETRIFY => update.is_petrified as i32,
            NETWORK_SCRIPT_ALPHA if update.is_faint => 64,
            NETWORK_SCRIPT_ALPHA => 255,
            NETWORK_SCRIPT_DEFLECT => update.deflects as i32,
            NETWORK_SCRIPT_HASTE => update.has_haste as i32,
            NETWORK_SCRIPT_OTHER_ENCHANT => update.has_other_enchantment as i32,
            NETWORK_SCRIPT_EQLEFT => update.left_weapon as i32,
            NETWORK_SCRIPT_EQRIGHT => update.right_weapon as i32,
            NETWORK_SCRIPT_EQCOL01 => update.colors as i32,
            NETWORK_SCRIPT_EQCOL23 => equipment(|equipment| equipment.colors),
            NETWORK_SCRIPT_EQSPEC1 => equipment(|equipment| equipment.specials[0]),
            NETWORK_SCRIPT_EQSPEC2 => equipment(|equipment| equipment.specials[1]),
            NETWORK_SCRIPT_EQHELM => equipment(|equipment| equipment.helmet),
            NETWORK_SCRIPT_EQBODY => equipment(|equipment| equipment.body_armor),
            NETWORK_SCRIPT_EQLEGS => equipment(|equipment| equipment.leg_armor),
            NETWORK_SCRIPT_CLASS => equipment(|equipment| equipment.class),
            NETWORK_SCRIPT_MOUNT_INDEX => self.mount as i32,
            _ => 0,
        }
    }

    /// Room updates and most messages are only for those who are in the same room, but the computers don't
    /// tell each other where they are yet.  So everyone gets everything, like in the original.
    fn send(&self, packet: &[u8]) {
        let Some(connection) = &self.connection else { return };
        for ip in &self.remotes {
            log!("INFO:     Sending to {ip}");
            if let Err(e) = connection.send(packet, SocketAddrV4::new(*ip, PORT)) {
                log!("INFO:     Got error...  {e}");
            }
        }
    }
}

fn until_0(name: &[u8]) -> &[u8] {
    name.split(|letter| *letter == 0).next().unwrap_or_default()
}

/// The first number of the address is in the lowest byte of what characters have.
fn to_number(ip: Ipv4Addr) -> u32 {
    u32::from_le_bytes(ip.octets())
}

// ---- turning it on

impl Game {
    /// Turns the network on.  Returns FALSE if that isn't possible.
    #[allow(dead_code)]
    pub fn network_setup(&mut self) -> bool {
        self.network = NetworkState::default();
        let index = self.sdf_find_filetype("NETLIST", SDF_FILE_IS_DAT);
        if index != NULL {
            self.network.script_names = self.sdf_file(index).as_chunks().0.to_vec();
            log!("INFO:   Found NETLIST.DAT...");
        }
        log!("INFO:   Trying to open up port {PORT} for UDP networking...");
        match Connection::open(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT)) {
            Ok(connection) => {
                self.network.connection = Some(connection);
                log!("INFO:   Network started okay!");
            }
            Err(e) => log!("ERROR:  Network failed!  {e}"),
        }
        self.network.is_on()
    }

    /// Adds another computer, by its address ("192.168.0.12") or its name.  Returns TRUE if that worked.
    #[allow(dead_code)]
    pub fn network_add_remote(&mut self, name: &str) -> bool {
        log!("INFO:   Trying to add {name} as a new remote...");
        let Some(ip) = find_computer(name) else {
            log!("ERROR:  Couldn't find the IP address...  Oh, well...");
            return false;
        };
        let remotes = &mut self.network.remotes;
        if remotes.contains(&ip) {
            log!("ERROR:  {ip} is already used by another remote...");
            return false;
        }
        if remotes.len() >= MAX_REMOTE {
            log!("ERROR:  Too many remotes all ready...  Oh, well...");
            return false;
        }
        log!("INFO:   Added {ip} as a new remote");
        remotes.push(ip);
        true
    }
}

// ---- sending

impl Game {
    /// Says something to all players in the room, or in the whole game if it starts with `<ALL>`.
    pub fn network_send_chat(&mut self, class: u8, speaker: Ptr, mut message: Ptr) {
        let is_for_all = self.mem.cstr(message).starts_with(b"<ALL>");
        if is_for_all {
            message += 5;
            if self.mem[message] == b' ' {
                message += 1;
            }
        }
        let mut packet = PacketWriter::new(packet::CHAT);
        packet.add(class);
        packet.add_text(self.mem.cstr(speaker));
        packet.add_text(self.mem.cstr(message));
        let packet = self.finish_packet(packet);

        // It's also shown here
        self.message_sanitize(message);
        self.message_add(message, speaker);
        let (who, message, speaker) =
            (if is_for_all { "game" } else { "room" }, self.mem.str(message), self.mem.str(speaker));
        log!("INFO:   Sending chat message {message} to all in {who} from speaker {speaker}");
        self.network.send(&packet);
    }

    /// Tells the others about all characters in the room that belong to this computer.
    #[allow(dead_code)]
    pub fn network_send_room_update(&mut self) {
        let room = self.map.map_current_room;
        if room >= MAX_MAP_ROOM {
            return;
        }
        let updates: Vec<CharacterUpdate> = characters()
            .filter(|ch| self.is_character_from(*ch, 0) && self.mem[ch.network_script()] != 0)
            .map(|ch| self.describe_character(ch))
            .collect();
        log!("INFO:   Sending room update packet to all in room ({} characters)", updates.len());
        self.message_add(TEXT_SENDING_ROOM_UPDATE_PACKET, TEXT_NETWORK);

        let mut packet = PacketWriter::new(packet::ROOM_UPDATE);
        packet.add_short(room);
        packet.add_short(0); // Should be the seed of the map
        packet.add(self.mem[MAP_ROOM_DATA + room as u32 * 40 + 29] & 0x1f); // Doors that are open
        packet.add(updates.len() as u8);
        updates.iter().for_each(|update| update.write(&mut packet));
        let packet = self.finish_packet(packet);
        self.network.send(&packet);
    }

    fn finish_packet(&mut self, packet: PacketWriter) -> Vec<u8> {
        let seed = self.random_number();
        packet.finish(seed, self.random_table())
    }

    /// What the others have to know about a character.
    fn describe_character(&self, ch: Character) -> CharacterUpdate {
        let place = |at: f32| (at * ROOM_HEIGHTMAP_PRECISION + 512.0) as i32 as u16 & 1023;
        let height = (self.mem.get(ch.z()) - self.mem.get(ch.floor_z())) * 0.5;
        let mount = self.mem.get(ch.mount());
        let enchantments = self.mem[ch.enchant_flags()];
        let other_enchantments =
            ENCHANT_FLAG_SUMMON_3 | ENCHANT_FLAG_LEVITATE | ENCHANT_FLAG_INVISIBLE | ENCHANT_FLAG_MORPH;
        // The packets have one byte for each item, so the others show no item rather than a wrong one
        let item = |slot| u8::try_from(self.mem.item(slot)).unwrap_or(0);
        let has_equipment = self.mem.get(ch.flags()) & CHAR_FULL_NETWORK != 0 || mount < MAX_CHARACTER;
        CharacterUpdate {
            number: ch.number() as u8,
            script: self.mem[ch.network_script()],
            x: place(self.mem.get(ch.x())),
            y: place(self.mem.get(ch.y())),
            z: height.clamp(0.0, 15.0) as u8,
            facing: (self.mem.get(ch.spin()) >> 8) as u8,
            action: self.mem[ch.action()],
            team: self.mem[ch.team()] & 3,
            is_poisoned: self.mem.get(ch.poison_timer()) > 0,
            is_petrified: self.mem.get(ch.petrify_timer()) > 0,
            is_faint: self.mem[ch.alpha()] < 128,
            deflects: enchantments & ENCHANT_FLAG_DEFLECT != 0,
            has_haste: enchantments & ENCHANT_FLAG_HASTE != 0,
            has_other_enchantment: enchantments & other_enchantments != 0,
            left_weapon: item(ch.weapon(0)),
            right_weapon: item(ch.weapon(1)),
            colors: self.mem[ch.equip_colors(0)],
            equipment: has_equipment.then(|| Equipment {
                colors: self.mem[ch.equip_colors(1)],
                specials: [item(ch.weapon(2)), item(ch.weapon(3))],
                helmet: item(ch.helmet()),
                body_armor: item(ch.body_armor()),
                leg_armor: item(ch.leg_armor()),
                class: self.mem[ch.class()],
                mount: (mount < MAX_CHARACTER).then_some(mount as u8),
            }),
        }
    }

    /// Whether the character is there, and belongs to the computer with that address.  0 is this one.
    fn is_character_from(&self, ch: Character, address: u32) -> bool {
        self.object.main_character_on[ch.number() as usize] != 0 && self.mem.get(ch.remote_address()) == address
    }
}

/// All of them, also those that aren't used.
fn characters() -> impl Iterator<Item = Character> {
    (0..MAX_CHARACTER as u32).map(Character::nth)
}

// ---- receiving

impl Game {
    /// Reads the next packet, if there's one.
    #[allow(dead_code)]
    pub fn network_listen(&mut self) {
        if let Some((packet, sender)) = self.network.connection.as_ref().and_then(Connection::receive) {
            log!("INFO:   Got a UDP packet from {sender}...  Length = {}", packet.len());
            self.read_packet(&packet, to_number(sender));
        }
    }

    fn read_packet(&mut self, packet: &[u8], sender: u32) {
        let Some(mut packet) = PacketReader::new(packet, self.random_table()) else { return };
        match packet.kind {
            packet::CHAT => {
                packet.read(); // The class
                self.mem.strcpy(run_string(0), packet.read_text());
                self.mem.strcpy(run_string(1), packet.read_text());
                self.message_sanitize(run_string(1));
                self.message_add(run_string(1), run_string(0));
            }
            packet::ROOM_UPDATE => self.read_room_update(packet, sender),
            _ => {}
        }
    }

    fn read_room_update(&mut self, mut packet: PacketReader, sender: u32) {
        let (room, seed) = (packet.read_short(), packet.read_short());
        if room != self.map.map_current_room || seed != 0 || self.network.script_names.is_empty() {
            return;
        }
        // The scripts of the characters that are in the packet give them their hits back
        for ch in characters() {
            if self.is_character_from(ch, sender) {
                self.mem[ch.hits()] = 0;
            }
        }
        packet.read(); // Doors that are open
        for _ in 0..packet.read() {
            let Some(update) = CharacterUpdate::read(&mut packet) else { break };
            self.read_character(update, sender);
        }
        // The others aren't there anymore
        for ch in characters() {
            if self.is_character_from(ch, sender) && self.mem[ch.hits()] == 0 {
                self.damage.global_attacker = ch.number();
                self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                self.character_event(ch, EVENT_DAMAGED);
            }
        }
    }

    /// Lets the script of a character do what the other computer told, after making the character if it's new.
    fn read_character(&mut self, update: CharacterUpdate, sender: u32) {
        let number = update.number;
        let mount = update.equipment.as_ref().and_then(|equipment| equipment.mount);
        let mount = mount.and_then(|mount| self.find_remote_character(mount, sender));
        self.network.mount = mount.map_or(MAX_CHARACTER, Character::number);
        self.network.is_new = false;
        self.network.update = update;
        let character = self.find_remote_character(number, sender).or_else(|| self.spawn_remote_character(sender));
        if let Some(ch) = character.filter(|ch| self.object.main_character_on[ch.number() as usize] != 0) {
            self.character_event(ch, EVENT_NETWORK_UPDATE);
        }
    }

    /// Finds a character by its number in the computer that it belongs to.
    fn find_remote_character(&self, number: u8, sender: u32) -> Option<Character> {
        characters().find(|ch| self.is_character_from(*ch, sender) && self.mem[ch.remote_number()] == number)
    }

    fn spawn_remote_character(&mut self, sender: u32) -> Option<Character> {
        let update = &self.network.update;
        let place = |at: u16| (at as f32 - 512.0) / ROOM_HEIGHTMAP_PRECISION;
        let (x, y, height) = (place(update.x), place(update.y), update.z as f32 * 2.0);
        let index = self.sdf_find_filetype(self.network.script_name(update.script), SDF_FILE_IS_RUN);
        if index == NULL {
            return None;
        }
        let z = self.room_heightmap_height(self.common.roombuffer, x, y) + height;
        let ch = Character::from_ptr(self.obj_spawn(CHARACTER, x, y, z, self.sdf_index_get_data(index), 65535))?;
        self.network.is_new = true;
        self.mem.set(ch.remote_address(), sender);
        self.mem[ch.remote_number()] = self.network.update.number;
        Some(ch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_found_by_name() {
        let mut network = NetworkState::default();
        assert_eq!(network.script_number(b"CPORC\0\0\0"), 0);
        network.script_names = vec![[0; 8], *b"CPORC\0\0\0", *b"CWATCHER", *b"CPORC\0\0\0"];
        assert_eq!(network.script_number(b"CPORC\0XY"), 1);
        assert_eq!(network.script_number(b"CWATCHER"), 2);
        assert_eq!(network.script_number(b"CWATCHE\0"), 0);
        assert_eq!(network.script_name(1), b"CPORC");
        assert_eq!(network.script_name(2), b"CWATCHER");
        assert_eq!(network.script_name(9), b"");
    }

    #[test]
    fn each_computer_is_added_once() {
        let mut game = Box::<Game>::default();
        assert!(game.network_add_remote("10.0.0.1"));
        assert!(!game.network_add_remote("10.0.0.1"));
        assert!(game.network_add_remote("10.0.0.2"));
        assert_eq!(game.network.remote_count(), 2);
        assert!(!game.network.is_on());
    }
}
