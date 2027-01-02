// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;
use std::collections::BTreeMap;

pub const CHARACTER: u8 = 0; // Object types...
pub const PARTICLE: u8 = 1;
pub const WINDOW: u8 = 2;
// What GoPoof() destroys...
pub const POOF_SELF: i32 = 0;
pub const POOF_TARGET: i32 = 1;
pub const POOF_ALL_OTHER_WINDOWS: i32 = 2;
pub const WARN_ALL_OTHER_WINDOWS: i32 = 3;
pub const POOF_STUCK_PARTICLES: i32 = 4;
pub const POOF_TARGET_STUCK_PARTICLES: i32 = 5;
pub const POOF_ALL_PARTICLES: i32 = 6;
pub const POOF_ALL_CHARACTERS: i32 = 7;
pub const CHARACTER_SIZE: i32 = 648; // The number of bytes for a character's data
pub const PARTICLE_SIZE: i32 = 88; // The number of bytes for a particle's data
pub const GLOBAL_SPAWN_OWNER: i32 = 0;
pub const GLOBAL_SPAWN_TARGET: i32 = 1;
pub const GLOBAL_SPAWN_TEAM: i32 = 2;
pub const GLOBAL_SPAWN_SUBTYPE: i32 = 3;
pub const GLOBAL_SPAWN_CLASS: i32 = 4;
pub const MAX_WINDOW: u32 = 16; // The maximum number of windows a machine can have open
pub const WINDOW_SIZE: i32 = 648; // The number of bytes for a window's data

/// The exact native weapon frame event which made a blade particle. Two
/// duplicate particles created by the same owner, frame and weapon bone
/// during one simulation tick are the same strike, not two hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WeaponStrike {
    pub owner: u16,
    pub tick: u32,
    pub frame: u16,
    pub bone: u8,
}

#[derive(Clone, Copy)]
struct WeaponContact {
    strike: WeaponStrike,
    targets: u128,
}

/// A sparse runtime-only contact ledger, never written into native object
/// records or saves. Original chopping swords can hit several different
/// enemies, and bosses without hurt invincibility still get one hit per swing.
#[derive(Clone, Default)]
pub(super) struct WeaponContacts(BTreeMap<u16, WeaponContact>);

impl WeaponContacts {
    pub fn register(&mut self, particle: u16, strike: WeaponStrike) {
        let targets = self.0.values().find(|v| v.strike == strike).map_or(0, |v| v.targets);
        self.0.insert(particle, WeaponContact { strike, targets });
    }

    pub fn registered(&self, particle: u16) -> bool { self.0.contains_key(&particle) }

    pub fn already_hit(&self, particle: u16, target: u16) -> bool {
        self.0.get(&particle).is_some_and(|v| v.targets & (1u128 << target) != 0)
    }

    pub fn record(&mut self, particle: u16, target: u16) {
        if let Some(strike) = self.0.get(&particle).map(|v| v.strike) {
            let bit = 1u128 << target;
            for v in self.0.values_mut().filter(|v| v.strike == strike) {
                v.targets |= bit;
            }
        }
    }

    pub fn forget_particle(&mut self, particle: u16) { self.0.remove(&particle); }

    pub fn forget_actor(&mut self, actor: u16) -> Vec<u16> {
        // A reused slot is a different target, and a reused owner's attack
        // must never inherit an earlier occupant's strike identity.
        let bit = !(1u128 << actor);
        let mut stale_owner_particles = Vec::new();
        self.0.retain(|&particle, v| {
            v.targets &= bit;
            if v.strike.owner == actor {
                stale_owner_particles.push(particle);
                false
            } else {
                true
            }
        });
        stale_owner_particles
    }

    pub fn clear(&mut self) { self.0.clear(); }
}

/// Native persistent offensive spells normally inherit the victim's 20-tick
/// hurt invulnerability. Custom bosses deliberately omit it; preserve that
/// boss vulnerability to other attacks, while rate-limiting only their
/// repeated contact with the same player's same persistent spell kind.
/// Runtime only, bounded by four players and current room boss actors.
#[derive(Clone, Default)]
pub(super) struct PersistentSpellContacts(BTreeMap<(u16, u16, u8), u32>);

impl PersistentSpellContacts {
    pub fn allow(&mut self, caster: u16, victim: u16, kind: u8, now: u32) -> bool {
        let key = (caster, victim, kind);
        // Firestorm is a projectile barrage (kind 3), not an ordinary
        // continuous field. Its boss impact window is deliberately 24 ticks.
        // All three established persistent spell kinds retain 20 ticks.
        let interval = if kind == 3 {24} else {20};
        if self.0.get(&key).is_some_and(|&last| now.wrapping_sub(last) < interval) {
            return false;
        }
        self.0.insert(key, now);
        true
    }
    pub fn forget_actor(&mut self, actor: u16) {
        self.0.retain(|&(caster, victim, _), _| caster != actor && victim != actor);
    }
    pub fn clear(&mut self) { self.0.clear(); }
}

#[derive(Clone)]
pub struct ObjectState {
    pub global_spawn_owner: u16,
    pub global_spawn_target: u16,
    pub global_spawn_team: u8,
    pub global_spawn_subtype: u8,
    pub global_spawn_class: u8,
    pub main_character_script_start: [Ptr; 128],
    pub main_particle_script_start: [Ptr; 4096],
    pub(super) weapon_contacts: WeaponContacts,
    pub(super) persistent_spell_contacts: PersistentSpellContacts,
    pub main_window_script_start: [Ptr; 16],
    /// F or I or others...
    pub property_type: [u8; 256],
    /// Offset of data for this property
    pub property_offset: [u16; 256],
    pub main_character_on: [u8; 128],
    pub main_character_reserve_on: [u8; 128],
    pub main_particle_on: [u8; 4096],
    pub main_unused_window: [u16; 16],
    pub main_window_order: [u16; 16],
    pub main_unused_character_count: u16,
    pub main_unused_particle_count: u16,
    pub main_unused_window_count: u16,
    pub main_used_window_count: u16,
    pub main_window_poof_count: u16,
    pub promotion_buffer: [u16; 16],
    pub promotion_count: u16,
    /// Goes behind all others, after all of them were drawn
    pub demoted_window: Option<u16>,
}

impl Default for ObjectState {
    fn default() -> Self {
        Self {
            global_spawn_owner: MAX_CHARACTER,
            global_spawn_target: MAX_CHARACTER,
            global_spawn_team: 0,
            global_spawn_subtype: 0,
            global_spawn_class: 255,
            main_character_script_start: [NULL; 128],
            main_particle_script_start: [NULL; 4096],
            weapon_contacts: WeaponContacts::default(),
            persistent_spell_contacts: PersistentSpellContacts::default(),
            main_window_script_start: [NULL; 16],
            property_type: [0; 256],
            property_offset: [0; 256],
            main_character_on: [0; 128],
            main_character_reserve_on: [0; 128],
            main_particle_on: [0; 4096],
            main_unused_window: [0; 16],
            main_window_order: [0; 16],
            main_unused_character_count: 0,
            main_unused_particle_count: 0,
            main_unused_window_count: 0,
            main_used_window_count: 0,
            main_window_poof_count: 0,
            promotion_buffer: [0; 16],
            promotion_count: 0,
            demoted_window: None,
        }
    }
}

impl Game {
    /// This function resets all of the lists for spawning objects
    pub fn obj_setup(&mut self) {
        self.damage.hostile_aggro.fill(None);
        self.damage.hostile_contact_last.fill(None);
        self.object.weapon_contacts.clear();
        self.object.persistent_spell_contacts.clear();
        self.encounter.reset();
        // Character list...
        for i in 0..MAX_CHARACTER {
            self.object.main_character_on[i as usize] = 0;
            self.object.main_character_reserve_on[i as usize] = 0;
        }
        self.object.main_unused_character_count = MAX_CHARACTER;

        // Particle list...
        for i in 0..MAX_PARTICLE {
            self.object.main_particle_on[i as usize] = 0;
        }
        self.object.main_unused_particle_count = MAX_PARTICLE;

        // Window list...
        for i in 0..MAX_WINDOW as u16 {
            self.object.main_unused_window[i as usize] = i;
        }
        self.object.main_unused_window_count = MAX_WINDOW as u16;
        self.object.main_used_window_count = 0;
    }

    /// This function searches the index for a RUN file that starts at file_start, and fills
    /// in the file_name if it finds one.  Fills in 0 if not.
    pub fn obj_get_script_name(&mut self, file_start: Ptr, file_name: Ptr) {
        for i in 0..self.datafile.sdf_num_files {
            let index = self.datafile.sdf_index + ((i as u32) << 4);

            let file_type = self.mem[index + 4] & 15;
            if file_type == SDF_FILE_IS_RUN {
                let data = self.sdf_index_get_data(index);
                if data == file_start {
                    if self.mem.strcmp(index + 8, "GENERIC") == 0 {
                        return;
                    }
                    self.mem.copy(file_name, index + 8, 8);
                    return;
                }
            }
        }
        self.mem[file_name] = 0;
    }

    /// This function spawns an object (CHARACTER, PARTICLE, or WINDOW) in the current_room.
    /// If we've run out of that type of object, the function returns NULL and doesn't spawn.
    /// Otherwise, it should return a pointer to the object's data (within the main arrays).
    /// If force_index is less than MAX_(whatever), that object number should be used instead
    /// of automagically assigning one...
    pub fn obj_spawn(
        &mut self,
        type_: u8,
        x: f32,
        y: f32,
        z: f32,
        script_file_start: Ptr,
        force_index: u16,
    ) -> Ptr {
        self.obj_spawn_mode(type_,x,y,z,script_file_start,force_index,true)
    }

    /// Allocate a guest visual replica without running its Spawn callback.
    pub(crate) fn obj_spawn_replica(&mut self, type_: u8, pos: [f32;3], script: Ptr) -> Ptr {
        let index=match type_ { CHARACTER=>MAX_CHARACTER, PARTICLE=>MAX_PARTICLE, _=>return NULL };
        self.obj_spawn_mode(type_,pos[0],pos[1],pos[2],script,index,false)
    }

    fn obj_spawn_mode(&mut self,type_:u8,x:f32,y:f32,mut z:f32,script_file_start:Ptr,force_index:u16,run_spawn:bool)->Ptr {
        // Stuff for setting team & owner & target on spawn...
        let new_team = self.object.global_spawn_team;
        let new_owner = self.object.global_spawn_owner;
        let new_target = self.object.global_spawn_target;
        let new_subtype = self.object.global_spawn_subtype;
        let new_class = self.object.global_spawn_class;
        self.object.global_spawn_owner = MAX_CHARACTER;
        self.object.global_spawn_target = MAX_CHARACTER;
        self.object.global_spawn_team = 0;
        self.object.global_spawn_subtype = 0;
        self.object.global_spawn_class = 255;
        let mut i: u16;

        if script_file_start != NULL {
            match type_ {
                CHARACTER => {
                    if force_index < MAX_CHARACTER {
                        // Use a specific character slot...
                        i = force_index;
                        if self.object.main_character_on[i as usize] == 0 {
                            self.object.main_unused_character_count -= 1;
                        }
                    } else if self.object.main_unused_character_count > 0 {
                        // Search for an empty character slot...
                        i = MAX_CHARACTER - 1;
                        while self.object.main_character_on[i as usize] != 0
                            || self.object.main_character_reserve_on[i as usize] != 0
                        {
                            if i == 0 {
                                // This shouldn't happen...
                                return NULL;
                            }
                            i -= 1;
                        }
                        self.object.main_unused_character_count -= 1;
                    } else {
                        // No character slots left...
                        return NULL;
                    }

                    // At this point, i should be the correct index to use for this object...
                    self.damage.hostile_aggro[i as usize] = None;
                    self.damage.hostile_contact_last[i as usize] = None;
                    self.object.persistent_spell_contacts.forget_actor(i);
                    for particle in self.object.weapon_contacts.forget_actor(i) {
                        // A forced actor-slot replacement must not transfer
                        // the previous actor's live sword to the new one.
                        self.obj_destroy(Particle::nth(particle as u32).ptr());
                    }
                    self.poof_tower_sigils(i);
                    self.encounter.spawned(i);
                    self.network_track_spawn(true, i as usize);
                    self.character.temp_character_bone_frame[i as usize] = NULL;
                    self.blessing.forget(i);
                    self.mystic.forget(i);
                    self.hubbin.forget(i);
                    self.arcane.0[i as usize] = Default::default();
                    self.tame.forget(i);
                    self.shape.forget(i);
                    let floor_z = self.room_heightmap_height_slow(self.common.roombuffer, x, y);
                    if z < floor_z {
                        z = floor_z;
                    }
                    self.object.main_character_on[i as usize] = 1;
                    let ch = Character::nth(i as u32);
                    self.mem.fill(ch.ptr(), 0, CHARACTER_SIZE as u32);
                    self.mem.set(ch.x(), x);
                    self.mem.set(ch.y(), y);
                    self.mem.set(ch.z(), z);
                    // Load default data...
                    self.mem.set(ch.goto_x(), x);
                    self.mem.set(ch.goto_y(), y);
                    self.mem.set(ch.hover_z(), z);
                    self.mem.set(ch.floor_z(), floor_z);
                    self.mem[ch.flatness()] = 255;
                    self.mem[ch.last_waypoint()] = 255;
                    self.mem[ch.next_waypoint()] = 255;
                    self.mem[ch.bone()] = NO_BONE;
                    self.mem[ch.action()] = ACTION_STAND;
                    self.mem[ch.default_action()] = ACTION_STAND;
                    self.mem.set(ch.side_x(), 1.0);
                    self.mem.set(ch.front_y(), 1.0);
                    self.mem.set(ch.up_z(), 1.0);
                    self.mem.set(ch.box_size(), 1.0);
                    self.mem.set(ch.flying_friction(), 0.95);
                    self.mem[ch.class()] = new_class;
                    self.mem[ch.brightness()] = 255;
                    self.mem[ch.alpha()] = 255;
                    self.mem[ch.height()] = 5;

                    // Fill in owner, target and team...
                    self.mem.set(ch.owner(), new_owner);
                    self.mem.set(ch.target(), new_target);
                    self.mem[ch.team()] = new_team;

                    // Default to no rider/mount...
                    self.mem.set(ch.rider(), 65535);
                    self.mem.set(ch.mount(), 65535);

                    // Fill in subtype (equipment colors 0 & 1...)
                    self.mem[ch.equip_colors(0)] = new_subtype;

                    // Fill in mana cost (so players without mana can buy it with stat points...)
                    self.mem[ch.mana_cost()] = 5;

                    // It isn't one of the room's objects...
                    self.mem[ch.room_object()] = 255;

                    self.object.main_character_script_start[i as usize] = script_file_start;
                    self.obj_get_script_name(
                        self.object.main_character_script_start[i as usize],
                        MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8,
                    );
                    self.mem[ch.network_script()] =
                        self.network.script_number(self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8, 8));
                    if run_spawn { self.fast_run_script(script_file_start, FAST_FUNCTION_SPAWN, ch.ptr()); }
                    return ch.ptr();
                }
                PARTICLE => {
                    if force_index < MAX_PARTICLE {
                        // Use a specific particle slot...
                        i = force_index;
                        if self.object.main_particle_on[i as usize] == 0 {
                            self.object.main_unused_particle_count -= 1;
                        }
                    } else if self.object.main_unused_particle_count > 0 {
                        // Search for an empty particle slot...
                        i = MAX_PARTICLE - 1;
                        while self.object.main_particle_on[i as usize] != 0 {
                            if i == 0 {
                                // This shouldn't happen...
                                return NULL;
                            }
                            i -= 1;
                        }
                        self.object.main_unused_particle_count -= 1;
                    } else {
                        // No particle slots left...
                        return NULL;
                    }

                    // At this point, i should be the correct index to use for this object...
                    self.object.main_particle_on[i as usize] = 1;
                    self.network_track_spawn(false, i as usize);
                    self.object.weapon_contacts.forget_particle(i);
                    self.thrown.forget(i);
                    let part = Particle::nth(i as u32);
                    self.mem.fill(part.ptr(), 0, PARTICLE_SIZE as u32);
                    self.mem.set(part.x(), x);
                    self.mem.set(part.y(), y);
                    self.mem.set(part.z(), z);
                    // Load default data...
                    self.mem.set(part.last_x(), x);
                    self.mem.set(part.last_y(), y + 0.0001);
                    self.mem.set(part.last_z(), z);
                    self.mem.set(part.length(), 1.0);
                    self.mem.set(part.width(), 1.0);
                    self.mem[part.just_spawned()] = 1; // Just spawn'd...
                    self.mem.set(part.stuck_to(), MAX_CHARACTER); // Who it's stuck to...

                    // Default tint color to white
                    self.mem[part.red()] = 255;
                    self.mem[part.green()] = 255;
                    self.mem[part.blue()] = 255;
                    self.mem[part.alpha()] = 255;

                    // Default damage type...
                    self.mem[part.damage_type()] = 15; // No flags, type 15

                    // Fill in owner, target and team...
                    self.mem.set(part.owner(), new_owner);
                    self.mem.set(part.target(), new_target);
                    self.mem[part.team()] = new_team;

                    self.object.main_particle_script_start[i as usize] = script_file_start;
                    if run_spawn { self.fast_run_script(script_file_start, FAST_FUNCTION_SPAWN, part.ptr()); }

                    // Attached PATTACK is a native weapon frame, unlike the
                    // intentionally recurring free PATTACK cone effects.
                    // The Spawn callback has now installed the hand bone.
                    if self.object.main_particle_on[i as usize] != 0
                        && self.mem.get(part.flags()) & PART_STUCK_ON != 0
                        && new_owner < MAX_CHARACTER && self.mem.get(part.stuck_to()) == new_owner
                    {
                        let attack = self.sdf_find_filetype("PATTACK", SDF_FILE_IS_RUN);
                        if attack != NULL && script_file_start == self.sdf_index_get_data(attack) {
                            self.object.weapon_contacts.register(i, WeaponStrike {
                                owner: new_owner,
                                tick: self.engine.main_game_frame,
                                frame: self.mem.get(Character::nth(new_owner as u32).frame()),
                                bone: self.mem[part.bone()],
                            });
                        }
                    }

                    return part.ptr();
                }
                WINDOW if self.object.main_unused_window_count > 0 => {
                    self.object.main_unused_window_count -= 1;
                    i = self.object.main_unused_window[self.object.main_unused_window_count as usize];
                    self.object.main_window_order[self.object.main_used_window_count as usize] = i;
                    self.object.main_used_window_count += 1;
                    let win = Window::nth(i as u32);
                    self.mem.set(win.x(), x);
                    self.mem.set(win.y(), y);
                    self.mem.set(win.z(), z);
                    self.mem.set(win.binding(), MAX_CHARACTER);

                    // Clear out equipment & model assigns, that the last window with this number left...
                    self.mem.fill(win.extra(0).ptr(), 0, 28);
                    self.mem.fill(win.item_high_bytes().ptr(), 0, 32);
                    self.mem.fill(win.model(0).ptr(), 0, 360);

                    self.object.main_window_script_start[i as usize] = script_file_start;
                    let unused_count = self.object.main_unused_window_count;
                    self.fast_run_script(script_file_start, FAST_FUNCTION_SPAWN, win.ptr());
                    if self.object.main_unused_window_count > unused_count {
                        // Window poofed in its Spawn() script...
                        self.object.main_window_poof_count -= 1;
                    }
                    return win.ptr();
                }
                _ => {}
            }
        }
        NULL
    }

    /// This function destroys an object that had been previously spawned, and shuffles
    /// around the data accordingly...
    pub fn obj_destroy(&mut self, object_data: Ptr) {
        if let Some(part) = Particle::from_ptr(object_data) {
            // It's a particle, so destroy it...
            let i = part.number();
            if self.object.main_particle_on[i as usize] != 0 {
                self.object.main_unused_particle_count += 1;
                self.object.main_particle_on[i as usize] = 0;
                self.object.weapon_contacts.forget_particle(i);
            }
        } else if let Some(ch) = Character::from_ptr(object_data) {
            // It's a character, so destroy it...
            let i = ch.number() as i32;
            if self.object.main_character_on[i as usize] != 0 {
                self.encounter.destroyed(i as u16);
                self.object.persistent_spell_contacts.forget_actor(i as u16);
                self.object.main_character_on[i as usize] = 0;
                if self.object.main_character_reserve_on[i as usize] == 0 {
                    self.object.main_unused_character_count += 1;
                }

                self.poof_stuck_particles(i as u16);
            }
        } else if let Some(win) = Window::from_ptr(object_data) {
            // It's a window, so destroy it...
            let i = win.number() as i32;
            self.object.main_unused_window[self.object.main_unused_window_count as usize] = i as u16;
            self.object.main_unused_window_count += 1;
            // Remove the window from the display order
            let mut refresh_script_already_ran = true;
            let mut j: i32 = 0;
            while j < self.object.main_used_window_count as i32 && self.object.main_window_order[j as usize] as i32 != i
            {
                if Window::nth(self.object.main_window_order[j as usize] as u32).ptr()
                    == self.script.current_object_data
                {
                    // The poof'd window comes after the current window...  That means we
                    // didn't run its refresh() script yet, and don't need to count it
                    // as being poof'd...
                    refresh_script_already_ran = false;
                }
                j += 1;
            }
            if refresh_script_already_ran {
                self.object.main_window_poof_count += 1;
            }
            self.object.main_used_window_count -= 1;
            while j < self.object.main_used_window_count as i32 {
                self.object.main_window_order[j as usize] = self.object.main_window_order[j as usize + 1];
                j += 1;
            }
        }
    }

    /// A delayed Tower effect must not follow a character slot reused for a new actor.
    /// The owner and target are transient, and nothing is added to the save format.
    fn poof_tower_sigils(&mut self, character: u16) {
        if self.object.main_unused_particle_count == MAX_PARTICLE {
            return;
        }
        let index = self.sdf_find_filetype("PTWSIGIL", SDF_FILE_IS_RUN);
        if index == NULL {
            return;
        }
        let script = self.sdf_index_get_data(index);
        for i in 0..MAX_PARTICLE as u32 {
            let part = Particle::nth(i);
            if self.object.main_particle_on[i as usize] != 0
                && self.object.main_particle_script_start[i as usize] == script
                && (self.mem.get(part.owner()) == character || self.mem.get(part.target()) == character)
            {
                self.obj_destroy(part.ptr());
            }
        }
    }

    /// Destroys all of the particles that are stuck to a character...
    fn poof_stuck_particles(&mut self, character: u16) {
        for i in 0..MAX_PARTICLE as u32 {
            let part = Particle::nth(i);
            if self.object.main_particle_on[i as usize] != 0
                && self.mem.get(part.flags()) & PART_STUCK_ON != 0
                && self.mem.get(part.stuck_to()) == character
            {
                self.object.main_unused_particle_count += 1;
                self.object.main_particle_on[i as usize] = 0;
                self.object.weapon_contacts.forget_particle(i as u16);
            }
        }
    }

    /// This function poofs all of the objects of a given type...
    pub fn obj_poof_all(&mut self, type_: u8) {
        if type_ == CHARACTER {
            self.object.weapon_contacts.clear();
            self.object.persistent_spell_contacts.clear();
            self.encounter.reset();
            for i in 0..MAX_CHARACTER {
                self.object.main_character_on[i as usize] = 0;
                self.object.main_character_reserve_on[i as usize] = 0;
            }
            self.object.main_unused_character_count = MAX_CHARACTER;

            // Turn off all local player controls...
            for i in 0..MAX_LOCAL_PLAYER as u16 {
                self.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, MAX_CHARACTER);
            }
        }
        if type_ == PARTICLE {
            self.object.weapon_contacts.clear();
            self.object.persistent_spell_contacts.clear();
            for i in 0..MAX_PARTICLE {
                self.object.main_particle_on[i as usize] = 0;
            }
            self.object.main_unused_particle_count = MAX_PARTICLE;
        }
        // Don't bother with windows...
    }

    /// This function puts a given window at the very top of the window_order.
    pub fn promote_window(&mut self, window: i32) {
        let mut i: i32 = 0;
        while i < self.object.main_used_window_count as i32
            && self.object.main_window_order[i as usize] as i32 != window
        {
            i += 1;
        }
        if i < self.object.main_used_window_count as i32 {
            // We found the given window in the current list, so remove it by moving everything
            // else back a slot...
            self.object.main_used_window_count -= 1;
            while i < self.object.main_used_window_count as i32 {
                self.object.main_window_order[i as usize] = self.object.main_window_order[i as usize + 1];
                i += 1;
            }
            self.object.main_window_order[self.object.main_used_window_count as usize] = window as u16;
            self.object.main_used_window_count += 1;
        }
    }

    /// Puts a window behind all others.
    pub fn demote_window(&mut self, window: u16) {
        let used = &mut self.object.main_window_order[..self.object.main_used_window_count as usize];
        if let Some(place) = used.iter().position(|number| *number == window) {
            used[..=place].rotate_right(1);
        }
    }

    /// This function gets an 8 character filename for each object's script.
    pub fn obj_recompile_start(&mut self) {
        // Do all windows
        for i in 0..self.object.main_used_window_count as i32 {
            let object = self.object.main_window_order[i as usize] as i32;
            self.obj_get_script_name(
                self.object.main_window_script_start[object as usize],
                MAIN_WINDOW_SCRIPT_NAME + object as u32 * 8,
            );
        }

        // Do all particles
        for i in 0..MAX_PARTICLE as i32 {
            if self.object.main_particle_on[i as usize] != 0 {
                self.obj_get_script_name(
                    self.object.main_particle_script_start[i as usize],
                    MAIN_PARTICLE_SCRIPT_NAME + i as u32 * 8,
                );
            }
        }

        // Do all characters
        for i in 0..MAX_CHARACTER as i32 {
            if self.object.main_character_on[i as usize] != 0 || self.object.main_character_reserve_on[i as usize] != 0
            {
                self.obj_get_script_name(
                    self.object.main_character_script_start[i as usize],
                    MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8,
                );
            }
        }
    }

    /// This function fills in the script_start for each object, based on the filename we
    /// found earlier.
    pub fn obj_recompile_end(&mut self) {
        // Do all windows
        let mut i: i32 = 0;
        while i < self.object.main_used_window_count as i32 {
            let object = self.object.main_window_order[i as usize] as i32;
            let mut index = self.sdf_find_filetype(MAIN_WINDOW_SCRIPT_NAME + object as u32 * 8, SDF_FILE_IS_RUN);
            if index != NULL {
                self.object.main_window_script_start[object as usize] = self.sdf_index_get_data(index);
            } else {
                // Try to use a generic script, so we don't have to respawn...
                // Generic is handled in the _start function, so the script doesn't get lost...
                index = self.sdf_find_filetype("GENERIC", SDF_FILE_IS_RUN);
                if index != NULL {
                    self.object.main_window_script_start[object as usize] = self.sdf_index_get_data(index);
                } else {
                    self.obj_destroy(Window::nth(object as u32).ptr());
                    i -= 1;
                }
            }
            i += 1;
        }

        // Do all particles
        i = 0;
        while i < MAX_PARTICLE as i32 {
            if self.object.main_particle_on[i as usize] != 0 {
                let mut index = self.sdf_find_filetype(MAIN_PARTICLE_SCRIPT_NAME + i as u32 * 8, SDF_FILE_IS_RUN);
                if index != NULL {
                    self.object.main_particle_script_start[i as usize] = self.sdf_index_get_data(index);
                } else {
                    // Try to use a generic script, so we don't have to respawn...
                    // Generic is handled in the _start function, so the script doesn't get lost...
                    index = self.sdf_find_filetype("GENERIC", SDF_FILE_IS_RUN);
                    if index != NULL {
                        self.object.main_particle_script_start[i as usize] = self.sdf_index_get_data(index);
                    } else {
                        self.obj_destroy(Particle::nth(i as u32).ptr());
                        i -= 1;
                    }
                }
            }
            i += 1;
        }

        // Do all characters
        i = 0;
        while i < MAX_CHARACTER as i32 {
            if self.object.main_character_on[i as usize] != 0 {
                let mut index = self.sdf_find_filetype(MAIN_CHARACTER_SCRIPT_NAME + i as u32 * 8, SDF_FILE_IS_RUN);
                if index != NULL {
                    self.object.main_character_script_start[i as usize] = self.sdf_index_get_data(index);
                } else {
                    // Try to use a generic script, so we don't have to respawn...
                    // Generic is handled in the _start function, so the script doesn't get lost...
                    index = self.sdf_find_filetype("GENERIC", SDF_FILE_IS_RUN);
                    if index != NULL {
                        self.object.main_character_script_start[i as usize] = self.sdf_index_get_data(index);
                    } else {
                        self.obj_destroy(Character::nth(i as u32).ptr());
                        i -= 1;
                    }
                }
            }
            i += 1;
        }
    }
}

// ---- what the scripts ask for

impl Game {
    /// The data of a character, if it's in the room.
    pub fn character_by_number(&self, number: i32) -> Ptr {
        if number < MAX_CHARACTER as i32 && self.object.main_character_on[number as usize] != 0 {
            Character::nth(number as u32).ptr()
        } else {
            NULL
        }
    }

    /// The data of a particle, if there's one with that number.
    pub fn particle_by_number(&self, number: i32) -> Ptr {
        if number < MAX_PARTICLE as i32 && self.object.main_particle_on[number as usize] != 0 {
            Particle::nth(number as u32).ptr()
        } else {
            NULL
        }
    }

    /// Creates a new object, in the middle of the script of another one, and returns a pointer to its data.
    pub fn spawn(&mut self, kind: u8, [x, y, z]: [f32; 3], script: Ptr) -> Ptr {
        let current_object = self.script.current_object_data;
        let current_item = self.script.current_object_item;
        let object = self.obj_spawn(kind, x, y, z, script, 65535);
        self.script.current_object_data = current_object;
        self.script.current_object_item = current_item;

        // Set the current frame to be the first frame of the current action...
        if let Some(ch) = Character::from_ptr(object).filter(|_| kind == CHARACTER) {
            let rdy = self.model_slot_get_ptr(ch.base_model().ptr());
            if rdy != NULL {
                let mut frame = self.mem.u16(rdy + 6 + self.mem[ch.action()] as u32 * 2);
                if frame == 65535 {
                    // Desired action from Spawn() not found, so default to stand action...
                    self.mem[ch.action()] = ACTION_STAND;
                    self.mem[ch.default_action()] = ACTION_STAND;
                    frame = self.mem.u16(rdy + 6 + ACTION_STAND as u32 * 2);
                }
                self.mem.set(ch.frame(), frame);
            }
        }
        object
    }

    /// Destroys the current object, or its target, or everything else that a `POOF_` thing says.
    ///
    /// The original kept the number of the character, or how many windows there were, in the same variable
    /// as `kind`, and then went on looking for what to do.  When character 7 lost its particles, all of the
    /// characters disappeared.
    pub fn go_poof(&mut self, kind: i32) {
        let current = self.script.current_object_data;
        match kind {
            POOF_SELF => self.obj_destroy(current),
            POOF_TARGET => {
                let target = self.mem.get(self.current_object().target());
                if target < MAX_CHARACTER {
                    self.obj_destroy(Character::nth(target as u32).ptr());
                }
            }
            POOF_ALL_OTHER_WINDOWS => {
                // Destroy all windows, except self (for menus)
                let mut i = 0;
                while i < self.object.main_used_window_count as usize {
                    let window = Window::nth(self.object.main_window_order[i] as u32).ptr();
                    if window != current {
                        self.obj_destroy(window);
                    } else {
                        i += 1;
                    }
                }
            }
            WARN_ALL_OTHER_WINDOWS => {
                // Give an Event() to all windows, except self (for menus)...
                // Since windows don't have an event byte, it's assumed that
                // the event function means that they're gonna be poof'd soon...
                let mut i = 0;
                while i < self.object.main_used_window_count as usize {
                    let number = self.object.main_window_order[i];
                    let window = Window::nth(number as u32).ptr();
                    if window != current {
                        let script = self.object.main_window_script_start[number as usize];
                        self.run_script_function(script, FAST_FUNCTION_EVENT, window);
                    }
                    i += 1;
                }
            }
            POOF_STUCK_PARTICLES => {
                if let Some(ch) = self.current_character() {
                    self.poof_stuck_particles(ch.number());
                }
            }
            POOF_TARGET_STUCK_PARTICLES => {
                let target = self.mem.get(self.current_object().target());
                if target < MAX_CHARACTER {
                    self.poof_stuck_particles(target);
                }
            }
            POOF_ALL_PARTICLES => {
                self.obj_poof_all(PARTICLE);
                self.script.enchant_cursor_active = false;
            }
            POOF_ALL_CHARACTERS => {
                self.obj_poof_all(CHARACTER);
                self.script.enchant_cursor_active = false;
            }
            _ => {}
        }
    }

    /// Sets something that every new character, particle or window gets.
    pub fn set_global_spawn(&mut self, what: i32, value: i32) {
        match what {
            GLOBAL_SPAWN_OWNER => self.object.global_spawn_owner = value as u16,
            GLOBAL_SPAWN_TARGET => self.object.global_spawn_target = value as u16,
            GLOBAL_SPAWN_TEAM => self.object.global_spawn_team = value as u8,
            GLOBAL_SPAWN_SUBTYPE => self.object.global_spawn_subtype = value as u8,
            GLOBAL_SPAWN_CLASS => self.object.global_spawn_class = value as u8,
            _ => {}
        }
    }

    /// Switches one character's data with another, basically changing their slot numbers...  Used in the
    /// morph code to ensure that owners & targets stay the same when the new character is spawn'd...
    pub fn character_swap(&mut self, first: i32, second: i32) {
        let numbers = 0..MAX_CHARACTER as i32;
        if !numbers.contains(&first) || !numbers.contains(&second) {
            return;
        }
        if first != second {
            self.invalidate_remote_actor(first as u16);
            self.invalidate_remote_actor(second as u16);
        }
        self.encounter.swap_slots(first as u16, second as u16);
        self.network_track_swap(first as usize, second as usize);
        let (first, second) = (first as u32, second as u32);
        self.swap_bytes(Character::nth(first).ptr(), Character::nth(second).ptr(), CHARACTER_SIZE as u32);
        self.swap_bytes(MAIN_CHARACTER_SCRIPT_NAME + first * 8, MAIN_CHARACTER_SCRIPT_NAME + second * 8, 8);

        let (first, second) = (first as usize, second as usize);
        self.object.main_character_script_start.swap(first, second);
        self.object.main_character_on.swap(first, second);
        self.object.main_character_reserve_on.swap(first, second);
    }

    fn swap_bytes(&mut self, first: Ptr, second: Ptr, size: u32) {
        for i in 0..size {
            let byte = self.mem[first + i];
            self.mem[first + i] = self.mem[second + i];
            self.mem[second + i] = byte;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_windows_start_clean_and_leave_characters_alone() {
        let mut game = Box::<Game>::default();
        game.obj_setup();
        let script = game.mem.malloc(64); // Doesn't have any function
        let number = game.object.main_unused_window[MAX_WINDOW as usize - 1] as u32;
        let (win, ch) = (Window::nth(number), Character::nth(number));

        // The character has things with it, and the window that was there before had them too
        let window_things = [(win.extra(0).ptr(), 28), (win.model(0).ptr(), 392)];
        let character_things = [(ch.item(0).ptr(), 28), (ch.model(0).ptr(), 392)];
        for (at, size) in window_things.into_iter().chain(character_things) {
            game.mem.fill(at, 7, size);
        }
        assert_eq!(game.obj_spawn(WINDOW, 1.0, 2.0, 3.0, script, 65535), win.ptr());
        for (at, size) in window_things {
            assert!(game.mem.slice(at, size).iter().all(|byte| *byte == 0));
        }
        for (at, size) in character_things {
            assert!(game.mem.slice(at, size).iter().all(|byte| *byte == 7));
        }
    }
}
