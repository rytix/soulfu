// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The Castle Arena is an optional practice run. The party and campaign are restored when it ends.
//!
//! The checkpoint is only in memory. Saving during practice saves the campaign before practice,
//! not the exercise, so a restart cannot bring temporary items or experience into the campaign.

use crate::base::mem::Mem;
use crate::prelude::*;
use crate::script::compiler::function_place;
use crate::world::{
    blessing::BlessingState, centipede::CentipedeState, shape::ShapeState, tame::TameState, thrown::ThrownState,
};

#[derive(Default)]
pub struct ArenaTraining {
    checkpoint: Option<Box<Campaign>>,
    exit: bool,
}

impl ArenaTraining {
    pub fn active(&self) -> bool {
        self.checkpoint.is_some()
    }

    pub(crate) fn take_checkpoint(&mut self) -> Option<Box<Campaign>> {
        self.checkpoint.take()
    }

    pub(crate) fn replace_checkpoint(&mut self, checkpoint: Option<Box<Campaign>>) {
        self.checkpoint = checkpoint;
    }
}

/// A named section of the existing script memory, without changing the saved game format.
struct Region {
    start: Ptr,
    bytes: Vec<u8>,
}

impl Region {
    fn new(mem: &Mem, start: Ptr, size: u32) -> Self {
        Self { start, bytes: mem.slice(start, size).to_vec() }
    }

    fn swap(&mut self, mem: &mut Mem) {
        mem.slice_mut(self.start, self.bytes.len() as u32).swap_with_slice(&mut self.bytes);
    }
}

#[derive(Clone, Copy)]
struct ReturnPlace {
    character: Character,
    xyz: [f32; 3],
    spin: u16,
}

/// Includes every actor, not just the party. This also rolls back items dropped, traded, or carried
/// by pets, as well as map objects and a party member's inventory window.
pub(crate) struct Campaign {
    memory: Vec<Region>,
    map: crate::world::map::MapState,
    objects: crate::world::object::ObjectState,
    blessing: BlessingState,
    mystic: crate::world::mystic::MysticState,
    hubbin: crate::world::hubbin::HubbinState,
    shape: ShapeState,
    tame: TameState,
    thrown: ThrownState,
    centipede: CentipedeState,
    arcane: crate::world::arcane::Library,
    luck: u16,
    random: u16,
    rand_state: u32,
    players: [u16; MAX_LOCAL_PLAYER as usize],
    return_places: Vec<ReturnPlace>,
    arena: u16,
    entry_frame: u32,
}

impl Campaign {
    fn capture(game: &Game, arena: u16, gate: i32) -> Self {
        let sizes = [
            (MAIN_CHARACTER_DATA, MAX_CHARACTER as u32 * CHARACTER_SIZE as u32),
            (MAIN_PARTICLE_DATA, MAX_PARTICLE as u32 * PARTICLE_SIZE as u32),
            (MAIN_WINDOW_DATA, MAX_WINDOW * WINDOW_SIZE as u32),
            (MAIN_CHARACTER_SCRIPT_NAME, MAX_CHARACTER as u32 * 8),
            (MAIN_PARTICLE_SCRIPT_NAME, MAX_PARTICLE as u32 * 8),
            (MAIN_WINDOW_SCRIPT_NAME, MAX_WINDOW * 8),
            (LOCAL_PLAYER_CHARACTER, MAX_LOCAL_PLAYER as u32 * 2),
            (MAP_ROOM_DATA, u32::from(game.map.num_map_room) * 40),
            (CAMERA_ROTATION_XY, 4),
        ];
        let players = std::array::from_fn(|i| {
            if game.input.player_device_type[i] == PLAYER_DEVICE_NONE {
                MAX_CHARACTER
            } else {
                game.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2)
            }
        });
        let gate = u32::try_from(gate).ok().filter(|i| *i < MAX_CHARACTER as u32).map(Character::nth);
        let mut return_places = Vec::new();
        if let Some(gate) = gate {
            let [x, y] = [game.mem.get(gate.x()), game.mem.get(gate.y())];
            let [fx, fy] = [game.mem.get(gate.front_x()), game.mem.get(gate.front_y())];
            let spin = game.mem.get(gate.spin());
            for (slot, i) in players.iter().copied().filter(|i| *i < MAX_CHARACTER).enumerate() {
                let ch = Character::nth(u32::from(i));
                let side = slot as f32 * 2.5 - 3.75;
                let [px, py] = [x + fx * 12.0 + fy * side, y + fy * 12.0 - fx * side];
                let pz = game.room_heightmap_height(game.common.roombuffer, px, py);
                let mount = game.mem.get(ch.mount());
                return_places.push(ReturnPlace { character: ch, xyz: [px, py, pz], spin });
                if mount < MAX_CHARACTER && game.object.main_character_on[mount as usize] != 0 {
                    let mount = Character::nth(u32::from(mount));
                    return_places.push(ReturnPlace { character: mount, xyz: [px, py, pz], spin });
                }
            }
        }
        Self {
            memory: sizes.into_iter().map(|(start, size)| Region::new(&game.mem, start, size)).collect(),
            map: game.map.clone(),
            objects: game.object.clone(),
            blessing: game.blessing.clone(),
            mystic: game.mystic.clone(),
            hubbin: game.hubbin.clone(),
            shape: game.shape.clone(),
            tame: game.tame.clone(),
            thrown: game.thrown.clone(),
            centipede: game.centipede.clone(),
            arcane: crate::world::arcane::Library(game.arcane.0),
            luck: game.script.global_luck_timer,
            random: game.random.next_random,
            rand_state: game.rand_state,
            players,
            return_places,
            arena,
            entry_frame: game.engine.main_game_frame,
        }
    }

    /// Used both to roll back the exercise and to save only the original campaign while it runs.
    pub(crate) fn swap(&mut self, game: &mut Game) {
        for region in &mut self.memory {
            region.swap(&mut game.mem);
        }
        std::mem::swap(&mut self.map, &mut game.map);
        std::mem::swap(&mut self.objects, &mut game.object);
        std::mem::swap(&mut self.blessing, &mut game.blessing);
        std::mem::swap(&mut self.mystic, &mut game.mystic);
        std::mem::swap(&mut self.hubbin, &mut game.hubbin);
        std::mem::swap(&mut self.shape, &mut game.shape);
        std::mem::swap(&mut self.tame, &mut game.tame);
        std::mem::swap(&mut self.thrown, &mut game.thrown);
        std::mem::swap(&mut self.centipede, &mut game.centipede);
        std::mem::swap(&mut self.arcane, &mut game.arcane);
        std::mem::swap(&mut self.luck, &mut game.script.global_luck_timer);
        std::mem::swap(&mut self.random, &mut game.random.next_random);
        std::mem::swap(&mut self.rand_state, &mut game.rand_state);
    }

    fn party_defeated(&self, game: &Game) -> bool {
        self.players.iter().enumerate().any(|(slot, &i)| {
            i < MAX_CHARACTER
                && (game.mem.u16(LOCAL_PLAYER_CHARACTER + slot as u32 * 2) != i
                    || game.object.main_character_on[i as usize] == 0
                    || game.mem[Character::nth(u32::from(i)).hits()] == 0)
        })
    }

    pub(crate) fn place_party(&self, game: &mut Game) {
        for place in &self.return_places {
            let ch = place.character;
            let [x, y, z] = place.xyz;
            game.mem.set(ch.x(), x);
            game.mem.set(ch.y(), y);
            game.mem.set(ch.z(), z);
            game.mem.set(ch.floor_z(), z);
            game.mem.set(ch.hover_z(), z + 1.0);
            game.mem.set(ch.goto_x(), x);
            game.mem.set(ch.goto_y(), y);
            game.mem.set(ch.velocity(), [0.0; 3]);
            game.mem.set(ch.spin(), place.spin);
            game.mem.set(ch.no_collision_timer(), 60);
        }
    }
}

impl Game {
    fn campaign_room(&mut self, number: i32, name: &str) -> bool {
        if !(0..i32::from(self.map.num_map_room)).contains(&number) {
            return false;
        }
        let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
        if index == NULL {
            return false;
        }
        let file = self.sdf_index_get_data(index) as i32;
        self.map_get(number, MAP_ROOM_SRF) == Some(file)
    }

    /// Called before CDOOR moves or destroys anybody. A real exit is deferred until no script is
    /// running, so it cannot overwrite restored actors when it returns to its caller.
    pub(crate) fn arena_transition(&mut self, door: i32, next: i32) -> bool {
        if let Some(checkpoint) = &self.arena_training.checkpoint {
            if i32::from(checkpoint.arena) != next {
                self.arena_training.exit = true;
                return true;
            }
            return false;
        }
        if !self.campaign_room(i32::from(self.map.map_current_room), "TOWN000") || !self.campaign_room(next, "ARENA000")
        {
            return false;
        }
        let checkpoint = Campaign::capture(self, next as u16, door);
        if checkpoint.party_defeated(self)
            || checkpoint.players.iter().all(|&i| i >= MAX_CHARACTER)
            || self.menu.is_open()
            || checkpoint.players.iter().enumerate().any(|(slot, &i)| i < MAX_CHARACTER && self.menu.is_busy(slot))
        {
            return true;
        }
        // Store a safe town position in the checkpoint, without moving anyone who is entering.
        let mut checkpoint = Box::new(checkpoint);
        checkpoint.swap(self);
        checkpoint.place_party(self);
        checkpoint.swap(self);
        self.arena_training.checkpoint = Some(checkpoint);
        false
    }

    fn arena_waves_complete(&self) -> bool {
        let index = self.sdf_find_filetype("PSPAWN", SDF_FILE_IS_RUN);
        if index == NULL {
            return false;
        }
        let script = self.sdf_index_get_data(index);
        let controllers = (0..MAX_PARTICLE as u32).filter(|&i| {
            self.object.main_particle_on[i as usize] != 0
                && self.object.main_particle_script_start[i as usize] == script
        });
        let mut count = 0;
        for i in controllers {
            count += 1;
            if self.mem[Particle::nth(i).misc(5)] < 52 {
                return false;
            }
        }
        count > 0
            && !(0..MAX_CHARACTER as u32).any(|i| {
                self.object.main_character_on[i as usize] != 0
                    && self.mem[Character::nth(i).team()] == TEAM_MONSTER
                    && self.mem[Character::nth(i).hits()] > 0
            })
    }

    /// Call a script from the end of a game tick, not from another running script.
    fn arena_call(&mut self, source: &str, name: &str, values: &[i32]) -> bool {
        let Some(place) = function_place(self, source.as_bytes(), name.as_bytes()) else {
            log!("ERROR:  Could not call {source}.{name}");
            return false;
        };
        let index = self.sdf_find_filetype(source, SDF_FILE_IS_RUN);
        if index == NULL {
            return false;
        }
        let run = self.sdf_index_get_data(index);
        let frame = self.mem.enter();
        let args = self.mem.alloca(values.len() as u32 * 4 + 4);
        for (i, &value) in values.iter().enumerate() {
            self.mem.set_i32(args + i as u32 * 4, value);
        }
        self.script.current_object_data = NULL;
        self.run_script(run + u32::from(place), run, values.len() as u8, args, 0, NULL);
        self.mem.leave(frame);
        true
    }

    pub fn arena_training_update(&mut self) {
        let Some(checkpoint) = self.arena_training.checkpoint.as_ref() else {
            return;
        };
        let defeat = checkpoint.party_defeated(self);
        let victory = self.arena_waves_complete();
        if !defeat && !victory && !self.arena_training.exit && self.map.map_current_room == checkpoint.arena {
            return;
        }
        let from = self.map.map_current_room;
        let town = checkpoint.map.map_current_room;
        // Build the normal town without the temporary actors. The checkpoint then replaces the
        // freshly spawned actors, particles, windows and map flags with their original copies.
        if function_place(self, b"MAPGEN", b"SETCURRENTROOM").is_none() {
            log!("ERROR:  Missing native town return; keeping the arena checkpoint");
            return;
        }
        self.obj_poof_all(CHARACTER);
        self.obj_poof_all(PARTICLE);
        if !self.arena_call("MAPGEN", "SETCURRENTROOM", &[i32::from(town)]) {
            log!("ERROR:  Could not return from the arena");
            return;
        }
        let mut checkpoint = self.arena_training.checkpoint.take().unwrap();
        let elapsed = self.engine.main_game_frame.wrapping_sub(checkpoint.entry_frame);
        checkpoint.swap(self);
        self.blessing.delay_for_practice(elapsed);
        self.mystic.delay_for_practice(elapsed);
        self.hubbin.delay_for_practice(elapsed);
        self.shape.delay_for_practice(elapsed);
        self.tame.delay_for_practice(elapsed);
        self.arena_training.exit = false;
        self.character_bone_frame_all();
        self.menu = Default::default();
        self.wheel = Default::default();
        self.aim = Default::default();
        self.script.enchant_cursor_active = false;
        self.message_reset();
        self.system_set(crate::script::system::SYS_CAMERARESET, 0, 0, 0);
        self.arena_call("PGAMEMUS", "MUSIC", &[i32::from(from), i32::from(town)]);
        self.arena_call(
            "ARENAQ",
            "TRAININGFINISHED",
            &[if defeat {
                0
            } else if victory {
                1
            } else {
                2
            }],
        );
    }
}
