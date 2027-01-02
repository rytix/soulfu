// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Session-only entity identities. The native slots may be reused; a lifetime
//! gets a new serial, and a slot swap carries its serial with the actor.
//! Zero is invalid. Nothing here is stored in the campaign save.

use crate::prelude::*;

pub(super) struct EntityIds {
    next: u64,
    pub(super) characters: Vec<u64>,
    pub(super) particles: Vec<u64>,
}
impl EntityIds {
    fn new() -> Self {
        Self { next: 1, characters: vec![0; MAX_CHARACTER as usize], particles: vec![0; MAX_PARTICLE as usize] }
    }
    fn assign(&mut self, character: bool, slot: usize) {
        let id = self.next;
        self.next = self.next.checked_add(1).unwrap_or(0);
        // Once exhausted, fail closed: every future ID is invalid.
        if id == 0 { self.next = 0; }
        if character { self.characters[slot] = id; }
        else { self.particles[slot] = id; }
    }
}
impl Game {
    #[cfg(test)]
    pub(crate) fn network_track_existing_entities_for_test(&mut self){self.network_start_entity_tracking();}
    pub(super) fn network_start_entity_tracking(&mut self) {
        let mut ids = EntityIds::new();
        for i in 0..MAX_CHARACTER as usize {
            if self.object.main_character_on[i] != 0 { ids.assign(true, i); }
        }
        for i in 0..MAX_PARTICLE as usize {
            if self.object.main_particle_on[i] != 0 { ids.assign(false, i); }
        }
        let camera=self.shared_camera();
        self.network.camera_reference=[camera.turn[0],camera.turn[1].clamp(MIN_CAMERA_Y,MAX_CAMERA_Y),(camera.wanted_distance.clamp(MIN_CAMERA_DISTANCE,MAX_CAMERA_DISTANCE)*100.).round() as u16];
        self.network.entity_ids = Some(Box::new(ids));
    }

    pub(crate) fn network_track_spawn(&mut self, character: bool, slot: usize) {
        if let Some(ids) = self.network.entity_ids.as_mut() { ids.assign(character, slot); }
    }

    pub(crate) fn network_track_swap(&mut self, a: usize, b: usize) {
        if let Some(ids) = self.network.entity_ids.as_mut() { ids.characters.swap(a, b); }
    }
}
