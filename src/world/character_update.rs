// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What happens to each character in a frame: its animation, its buttons, walking and falling, water,
//! and everything that runs out after some time.
//!
//! Many of these steps tell the character's script about something.  The script can change anything,
//! also the character itself, so the order of the steps matters.

use crate::base::field::Field;
use crate::base::mem::Mem;
use crate::prelude::*;

/// How high a step can be without being a wall
pub(super) const CLIMB_HEIGHT: f32 = 1.75;
const WALL_COLLISION_DELAY: u8 = 20;
const BOUNCE_SCALE: f32 = -0.35;
const NUMBER_OF_COLLISION_ITERATIONS: u16 = 8;
/// Entries of the sine table between the points around a character that are checked for walls
const COLLISION_POINT_STEP: usize = 256;
/// A defense against fire of this much is enough for walking in lava
const LAVA_DEFENSE: i8 = 4;
/// For an action that a model doesn't have
const NO_FRAME: u16 = 65535;

/// The frames of a model, and where each action starts.
#[derive(Clone, Copy)]
struct ModelFrames {
    num: u16,
    first_frames: Ptr,
    table: Ptr,
}

impl ModelFrames {
    fn new(mem: &Mem, model: Ptr) -> Self {
        let num_base_model = mem[model + 3] as u32;
        let first_frames = model + 6;
        let base_models = first_frames + 256 + MAX_DDD_SHADOW_TEXTURE;
        ModelFrames {
            num: mem.u16(model + 4),
            first_frames,
            table: base_models + num_base_model * 20 * DETAIL_LEVEL_MAX,
        }
    }

    /// Where the data of a frame is.  It starts with the action that the frame belongs to.
    fn data(self, mem: &Mem, frame: u16) -> Ptr {
        mem.u32(self.table + frame as u32 * BONE_FRAME_ENTRY_SIZE)
    }

    fn has_next(self, frame: u16) -> bool {
        (frame as i32) < self.num as i32 - 1
    }

    /// The first frame of an action, or [`NO_FRAME`].
    fn first(self, mem: &Mem, action: u8) -> u16 {
        mem.u16(self.first_frames + action as u32 * 2)
    }
}

/// How a character is when its turn to be updated starts.  The scripts that run after that don't
/// change this.
#[derive(Clone, Copy)]
struct Now {
    ch: Character,
    height: f32,
    /// With the one from haste
    dexterity: u8,
    model: ModelFrames,
    frame_data: Ptr,
    /// What the frame shows.  The character may already want to do something else.
    action: u8,
    /// What the frame after it shows
    next_action: u8,
    /// `FRAME_EVENT_LEFT` and the others
    events: u8,
}

impl Now {
    /// How far the character walks in this frame, to its side and to its front.
    fn steps(&self, mem: &Mem, scale: f32) -> [f32; 2] {
        mem.floats(self.frame_data + 3).map(|step: f32| self.with_dexterity(step * scale))
    }

    fn with_dexterity(&self, speed: f32) -> f32 {
        speed + speed * self.dexterity as f32 * 0.02
    }
}

impl Game {
    /// This function moves the characters around and stuff.
    pub fn character_update_all(&mut self) {
        self.tame_update();
        self.shape_update();
        let hollow_index=self.sdf_find_filetype("CHOLLOW",SDF_FILE_IS_RUN);
        let hollow_script=if hollow_index==NULL{NULL}else{self.sdf_index_get_data(hollow_index)};
        let mut devourer_pending=None;
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                let ch=Character::nth(i as u32);
                let hollow=hollow_script!=NULL && self.object.main_character_script_start[i as usize]==hollow_script;
                let airborne=hollow && self.mem[ch.ai_state()]==3
                    && self.mem.get(ch.flags())&CHAR_ON_GROUND==0
                    && self.mem.get(ch.velocity_z())< -0.02
                    && self.mem.get(ch.z())>self.mem.get(ch.floor_z())+0.015;
                if hollow {
                    self.hollow_reaction_tick(ch);
                }
                self.character_update(ch);
                if self.mem[ch.chosen()]==1 && self.mem[ch.ai_state()]==2
                    && self.object.main_character_on[i as usize]!=0 && self.devourer_phase(ch)==Some(0) {
                    devourer_pending=Some(ch);
                }
                // The reactive hop can land after its 18-tick decision timer.
                // Observe the real native floor transition, never set FALL_ON
                // or manufacture an event/extra collision.
                if airborne && self.object.main_character_on[i as usize]!=0
                    && self.object.main_character_script_start[i as usize]==hollow_script
                    && self.mem[ch.ai_state()]==3
                    && self.mem.get(ch.flags())&CHAR_ON_GROUND!=0 {
                    self.hollow_audio_effect(ch,"HKSLAND",195);
                }
            } else {
                self.character.grimoire_lift[i as usize] = 0;
            }
        }
        if let Some(parent)=devourer_pending{self.devourer_split_tick(parent);}
        self.abyss_spawn_rewards();
        self.encounter_sync();
    }

    fn character_update(&mut self, ch: Character) {
        self.arcane_tick(ch);
        self.mystic_tick(ch);
        self.hubbin_tick(ch);
        self.grimoire_pose_update(ch);
        self.character_update_eyes(ch);
        self.character_update_mouth(ch);
        let now = self.character_now(ch);

        self.character_check_rider(ch);
        if let Some(mount) = self.character_check_mount(ch) {
            self.character_ride(&now, mount);
        } else {
            self.character_move(&now);
        }

        if now.events & 15 != 0 && !self.hubbin_throw_frame(ch,now.action,now.events) {
            self.mem[ch.event()] = now.events;
            self.character_run(ch, FAST_FUNCTION_FRAMEEVENT);
        }
        self.character_next_frame(&now);
        self.character_update_timers(ch);
        self.arcane_field_movement(ch);
    }

    fn character_run(&mut self, ch: Character, function: u32) {
        let script = self.object.main_character_script_start[ch.number() as usize];
        self.fast_run_script(script, function, ch.ptr());
    }

    /// Tells the character's script what just happened.
    pub fn character_event(&mut self, ch: Character, event: u8) {
        self.mem[ch.event()] = event;
        self.character_run(ch, FAST_FUNCTION_EVENT);
    }

    fn character_is_petrified(&self, ch: Character) -> bool {
        self.mem.get(ch.petrify_timer()) > 0
    }

    fn character_has_flag(&self, ch: Character, flag: u16) -> bool {
        self.mem.get(ch.flags()) & flag != 0
    }

    fn character_set_flag(&mut self, ch: Character, flag: u16, is_on: bool) {
        let flags = self.mem.get(ch.flags());
        self.mem.set(ch.flags(), if is_on { flags | flag } else { flags & !flag });
    }

    /// Stop an already-started attack of the Elf's companion while it waits
    /// for a new tame. Do not interrupt falling, jumping, damage or death.
    pub(super) fn character_pause_tame_attack(&mut self, ch: Character) {
        let attacks = |action: u8| {
            (ACTION_BASH_LEFT as i32..=ACTION_ATTACK_FAIL).contains(&(action as i32))
                || (ACTION_MAGIC..=ACTION_SPECIAL_0).contains(&(action as i32))
        };
        let action = self.mem[ch.action()];
        if !attacks(action) && action != ACTION_STAND && action != ACTION_WALK {
            return;
        }
        let file = self.model_slot_get_ptr(ch.base_model().ptr());
        if file == NULL {
            return;
        }
        let model = ModelFrames::new(&self.mem, file);
        let frame = self.mem.get(ch.frame());
        if !attacks(action) && (frame >= model.num || !attacks(self.mem[model.data(&self.mem, frame)])) {
            return;
        }
        let first = model.first(&self.mem, ACTION_STAND);
        if first != NO_FRAME {
            self.character_stand(ch);
            self.mem.set(ch.frame(), first);
        }
    }
    fn character_stand(&mut self, ch: Character) {
        self.mem[ch.action()] = ACTION_STAND;
        self.mem[ch.default_action()] = ACTION_STAND;
    }
}

// ---- animation

impl Game {
    fn character_update_eyes(&mut self, ch: Character) {
        if self.mem[ch.eye_action()] == 0 {
            return;
        }
        let model = self.model_slot_get_ptr(ch.eyes_model().ptr());
        if model != NULL {
            let model = ModelFrames::new(&self.mem, model);
            if model.num > 1 {
                self.character_next_face_frame(model, ch.eye_action(), ch.eye_frame());
                return;
            }
        }

        // The eyes are a picture that moves over the face, which has 32 frames for blinking
        if (ACTION_KNOCK_OUT_BEGIN..=ACTION_KNOCK_OUT_STUN as u8).contains(&self.mem[ch.action()]) {
            // Closed
            self.mem.set(ch.eye_frame(), 7);
        } else if self.mem.get(ch.eye_frame()) < 31 {
            self.mem.set(ch.eye_frame(), self.mem.get(ch.eye_frame()) + 1);
        } else {
            self.mem[ch.eye_action()] = 0;
            self.mem.set(ch.eye_frame(), 0);
        }
    }

    fn character_update_mouth(&mut self, ch: Character) {
        if self.mem[ch.mouth_action()] == 0 {
            return;
        }
        let model = self.model_slot_get_ptr(ch.mouth_model().ptr());
        if model != NULL {
            self.character_next_face_frame(ModelFrames::new(&self.mem, model), ch.mouth_action(), ch.mouth_frame());
        }
    }

    /// Goes on with what the eyes or the mouth do.  They go back to action 0 after that.
    fn character_next_face_frame(&mut self, model: ModelFrames, action: Field<u8>, frame: Field<u16>) {
        let shown = self.mem.get(frame);
        let mut next = NO_FRAME;
        if model.has_next(shown) {
            let shown_action = self.mem[model.data(&self.mem, shown)];
            if shown_action != self.mem[action] {
                next = model.first(&self.mem, self.mem[action]);
            } else if shown_action == self.mem[model.data(&self.mem, shown + 1)] {
                next = shown + 1;
            }
        }
        if next == NO_FRAME {
            self.mem[action] = 0;
            next = model.first(&self.mem, 0);
        }
        self.mem.set(frame, next);
    }

    /// Finds what the character does in this frame.  Fast ones skip a frame now and then.
    fn character_now(&mut self, ch: Character) -> Now {
        let mut dexterity = self.mem[ch.dexterity()];
        if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_HASTE != 0 {
            dexterity = dexterity.wrapping_add(25);
        }
        let model = ModelFrames::new(&self.mem, self.model_slot_get_ptr(ch.base_model().ptr()));
        let mut now = Now {
            ch,
            height: self.mem[ch.height()] as f32,
            dexterity,
            model,
            frame_data: NULL,
            action: 0,
            next_action: 0,
            events: 0,
        };
        self.character_read_frame(&mut now);

        let is_petrified = self.character_is_petrified(ch);
        let is_skipping = match dexterity {
            0..20 => false,
            // 1.25 times as fast
            20..40 => self.engine.main_game_frame & 3 == 3,
            // 1.5 times
            40..=60 => self.engine.main_game_frame & 1 != 0,
            // Twice as fast
            _ => true,
        };
        if is_skipping
            && self.mem[ch.action()] != ACTION_BONING
            && !is_petrified
            && !self.mystic_rune_action(ch)
            && !self.shape_authored_timing(ch, now.action)
        {
            let frame = self.mem.get(ch.frame());
            if model.has_next(frame) && now.next_action == now.action {
                self.mem.set(ch.frame(), frame + 1);
                self.character_read_frame(&mut now);
            }
        }
        if is_petrified {
            now.events = 0;
        }
        now
    }

    /// The events of a frame are added to those that are already there.
    fn character_read_frame(&self, now: &mut Now) {
        let frame = self.mem.get(now.ch.frame());
        let next_data = now.model.data(&self.mem, if now.model.has_next(frame) { frame + 1 } else { 0 });
        now.frame_data = if frame < now.model.num { now.model.data(&self.mem, frame) } else { next_data };
        now.action = self.mem[now.frame_data];
        now.next_action = self.mem[next_data];
        now.events |= self.mem[now.frame_data + 1];
    }

    /// Goes on with the action, or starts the one that the character wants to do now.
    fn character_next_frame(&mut self, now: &Now) {
        let Now { ch, model, .. } = *now;
        let action = self.mem[ch.action()];
        if action == ACTION_BONING || self.character_is_petrified(ch) {
            return;
        }

        let mut frame;
        if now.action != action {
            frame = model.first(&self.mem, action);
            if frame == NO_FRAME && (ACTION_BASH_LEFT..=ACTION_SLASH_RIGHT).contains(&action) {
                // Another attack with the same hand instead
                let hand = action & 1;
                let attacks = [ACTION_BASH_LEFT | hand, ACTION_THRUST_LEFT | hand, ACTION_SLASH_LEFT | hand];
                if let Some(attack) = attacks.into_iter().find(|i| model.first(&self.mem, *i) != NO_FRAME) {
                    self.mem[ch.action()] = attack;
                    frame = model.first(&self.mem, attack);
                }
            }
            if frame == NO_FRAME {
                frame = self.character_stand_or_jump(now);
            }
        } else if now.next_action != action {
            // Done with this one
            self.mem[ch.action()] = self.mem[ch.default_action()];
            frame = model.first(&self.mem, self.mem[ch.action()]);
            if frame == NO_FRAME {
                frame = self.character_stand_or_jump(now);
                self.mem[ch.default_action()] = self.mem[ch.action()];
            }
        } else {
            frame = self.mem.get(ch.frame()) + 1;
        }
        self.mem.set(ch.frame(), frame);
    }

    /// For when the model doesn't have what it should do.  Returns the first frame.
    fn character_stand_or_jump(&mut self, now: &Now) -> u16 {
        let can_stand = now.model.first(&self.mem, ACTION_STAND) != NO_FRAME;
        let action = if can_stand { ACTION_STAND } else { ACTION_JUMP };
        self.mem[now.ch.action()] = action;
        now.model.first(&self.mem, action)
    }
}

// ---- riding

impl Game {
    /// Finds out if the rider is gone.
    fn character_check_rider(&mut self, ch: Character) {
        let rider = self.mem.get(ch.rider());
        if rider < MAX_CHARACTER
            && (self.object.main_character_on[rider as usize] == 0
                || self.mem.get(Character::nth(rider as u32).mount()) != ch.number())
        {
            self.mem.set(ch.rider(), MAX_CHARACTER);
            self.character_event(ch, EVENT_DISMOUNTED);
        }
    }

    /// Returns the character that this one rides on.  It falls off if that can't be ridden anymore.
    fn character_check_mount(&mut self, ch: Character) -> Option<Character> {
        let number = self.mem.get(ch.mount());
        if number >= MAX_CHARACTER {
            return None;
        }
        let mount = Character::nth(number as u32);
        if self.object.main_character_on[number as usize] != 0
            && self.character_has_flag(mount, CHAR_CAN_BE_MOUNTED)
            && !self.character_is_petrified(mount)
        {
            return Some(mount);
        }
        self.mem.set(ch.mount(), 65535);
        self.character_stand(ch);
        self.character_event(ch, EVENT_DISMOUNTED);
        None
    }

    /// Somebody who rides isn't moved here, that's done where its bones are.
    fn character_ride(&mut self, now: &Now, mount: Character) {
        let ch = now.ch;
        let is_player = (0..4).any(|i| self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) == mount.number());
        if !is_player {
            self.character_steer_mount(ch, mount);
        }
        let mouth_z = self.mem.get(ch.z()) + now.height;
        self.character_check_drowning(ch, mouth_z);

        let floor_z = self.character_floor(ch, -9999.0);
        self.mem.set(ch.floor_z(), floor_z);
    }

    /// The mount gets the buttons of its rider, and goes where the rider wants to.
    fn character_steer_mount(&mut self, ch: Character, mount: Character) {
        if self.character_is_petrified(ch) {
            // Not a very good driver...
            for ch in [ch, mount] {
                for i in 0..4 {
                    self.mem[ch.button_timer(i)] = 0;
                }
                self.mem[ch.button_flags()] = 0;
                self.mem[ch.button_axis()] = 0;
            }
            let [x, y, _] = self.mem.get(mount.position());
            self.mem.set(mount.goto(), [x, y]);
            return;
        }

        for i in 0..4 {
            self.mem[mount.button_timer(i)] = self.mem[ch.button_timer(i)].max(self.mem[mount.button_timer(i)]);
            self.mem[ch.button_timer(i)] = 0;
        }
        self.mem[mount.button_flags()] |= self.mem[ch.button_flags()];
        self.mem[ch.button_flags()] = 0;
        self.mem[mount.button_axis()] = self.mem[ch.button_axis()];
        self.mem[ch.button_axis()] = 0;

        // Halfway between where both of them want to go
        let way = self.character_way_to_goto(ch);
        let (position, goto) = (self.mem.get(mount.position()), self.mem.get(mount.goto()));
        self.mem.set(mount.goto(), [X, Y].map(|i| (way[i] + position[i] + goto[i]) * 0.5));
    }
}

// ---- moving

impl Game {
    fn character_move(&mut self, now: &Now) {
        let ch = now.ch;
        if !self.character_is_petrified(ch) {
            self.character_run_buttons(ch);
        }
        self.arcane_target_preview(ch);
        let is_turning = self.character_turn(ch);

        if self.character_has_flag(ch, CHAR_GRAVITY_ON) {
            self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) + GRAVITY);
        }
        // Only on a platform it's known already.  The last check of the characters against each other
        // found that out.
        let mut on_ground = self.character_has_flag(ch, CHAR_ON_PLATFORM);
        self.character_set_flag(ch, CHAR_ON_PLATFORM, false);

        let mut has_hit_wall = self.character_collide_with_room(ch);
        // A route can be safe while the model's old facing still walks toward
        // the precipice during its turn. Validate the actual resolved next
        // displacement, not the AI destination, before advancing its center.
        if self.forest_bridge_turn_before_step(ch) {
            self.character_collide_with_room(ch);
        }
        if self.forest_hunter_stop_unsafe_step(ch) {
            self.character_collide_with_room(ch);
            has_hit_wall = true;
        }
        if self.forest_armadillo_brake_at_prey(ch) {
            self.character_collide_with_room(ch);
        }
        let [position, velocity] = [ch.position(), ch.velocity()].map(|field| self.mem.get(field));
        self.mem.set(ch.position(), [X, Y, Z].map(|i| position[i] + velocity[i]));
        on_ground |= self.character_stay_in_room(ch);
        if self.character_has_flag(ch, CHAR_HOVER_ON) {
            self.character_hover(ch, on_ground);
            on_ground = false;
        }
        // The delay is there to not tell it all the time
        if has_hit_wall && self.mem[ch.collision_delay()] == 0 {
            self.mem[ch.collision_delay()] = WALL_COLLISION_DELAY;
            self.character_event(ch, EVENT_HIT_WALL);
        }

        let in_water = self.mem.get(ch.z()) < self.room.room_water_level;
        if in_water {
            on_ground = self.character_update_in_water(now, on_ground);
        } else {
            self.character_update_out_of_water(ch);
        }

        if on_ground && self.character_has_flag(ch, CHAR_FALL_ON) {
            self.character_set_flag(ch, CHAR_FALL_ON, false);
            self.character_event(ch, EVENT_HIT_FLOOR);
        }
        self.character_set_flag(ch, CHAR_ON_GROUND, on_ground);

        self.character_make_matrix(ch);
        if on_ground {
            self.character_walk(now, is_turning, in_water);
        } else {
            self.character_fly(now);
        }
    }

    /// CJPTATU's native root motion continues while its shell completes
    /// the final rotation, even after its AI queues OPEN. Brake the actual
    /// approach at the living prey's hull; do not push either character or
    /// change the existing rolling/opening frames, cadence or contact damage.
    fn forest_armadillo_brake_at_prey(&mut self, ch: Character) -> bool {
        if self.mem[ch.action()] != ACTION_WALK || self.mem[ch.hits()] == 0
            || !matches!(self.mem[ch.team()], TEAM_MONSTER | TEAM_EVIL)
            || self.mem.get(ch.owner()) < MAX_CHARACTER || self.mem.get(ch.mount()) < MAX_CHARACTER
            || self.mem.get(ch.rider()) < MAX_CHARACTER || self.tame_holding(ch)
            || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32*8,8) != b"CJPTATU\0"
        { return false; }
        let source = self.mem.get(ch.target());
        if source >= MAX_CHARACTER || source == ch.number() || self.object.main_character_on[source as usize] == 0 {
            return false;
        }
        let prey = Character::nth(source as u32);
        if self.mem[prey.hits()] == 0 || self.mem[prey.team()] == self.mem[ch.team()]
            || self.mem[prey.team()] == TEAM_NEUTRAL || self.character_has_flag(prey,CHAR_NO_COLLISION)
        { return false; }
        let [x,y,z] = self.mem.get(ch.position());
        let [px,py,pz] = self.mem.get(prey.position());
        if (z-pz).abs() > 1.5 { return false; }
        let [vx,vy,_] = self.mem.get(ch.velocity());
        let current = (x-px).hypot(y-py);
        let next = (x+vx-px).hypot(y+vy-py);
        let stop = self.mem.get(ch.box_size()) + self.mem.get(prey.box_size()) + 0.20;
        // No barrier is imposed on an actual contact already made by prey,
        // knockback or another actor. It remains an ordinary native bump.
        if next >= current || next >= stop { return false; }
        self.mem.set(ch.velocity_x(),0.0);
        self.mem.set(ch.velocity_y(),0.0);
        self.mem[ch.default_action()] = ACTION_SPECIAL_1 as u8;
        true
    }

    /// The centipede's model moves along its actual old facing while turning.
    /// At the bridge, turn in place rather than walk sideways off the chosen
    /// safe route. No synthetic wall event, attack change or position jump.
    fn forest_bridge_turn_before_step(&mut self,ch:Character)->bool {
        if self.mem[ch.action()]!=ACTION_WALK {return false;}
        let target=self.mem.get(ch.target());
        if target>=MAX_CHARACTER || self.object.main_character_on[target as usize]==0 {return false;}
        let target=Character::nth(target as u32);
        let [x,y,_]=self.mem.get(ch.position());
        let [tx,ty,_]=self.mem.get(target.position());
        if self.forest_bridge_crossing(ch,[x,y],[tx,ty]).is_none(){return false;}
        let [gx,gy]=self.mem.get(ch.goto());let [vx,vy,_]=self.mem.get(ch.velocity());
        let d=(gx-x).hypot(gy-y);let speed=vx.hypot(vy);
        if d<0.8 || speed<0.001 || ((gx-x)*vx+(gy-y)*vy)>=0.85*d*speed {return false;}
        self.mem.set(ch.velocity_x(),0.0);self.mem.set(ch.velocity_y(),0.0);true
    }

    /// Only ordinary hostile ground hunters opt into CFOREST's no-drop
    /// policy. Authored jumps, attacks, hit reactions, swimming, tamed fauna,
    /// heroes/mounts and bosses keep their original native physics.
    fn forest_hunter_stop_unsafe_step(&mut self, ch: Character) -> bool {
        let script = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8);
        if !matches!(script, b"CJPFROG\0" | b"CJPJAG\0\0" | b"CJPMONK\0" | b"CJPTATU\0" | b"CJPCENT\0")
            || !matches!(self.mem[ch.team()], TEAM_MONSTER | TEAM_EVIL)
            || self.mem[ch.hits()] == 0 || self.mem.get(ch.owner()) < MAX_CHARACTER
            || self.mem.get(ch.mount()) < MAX_CHARACTER || self.mem.get(ch.rider()) < MAX_CHARACTER
            || self.tame_holding(ch) || !matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK)
            || self.character_has_flag(ch, CHAR_HOVER_ON) || self.character_is_petrified(ch)
        { return false; }
        let [x,y,z] = self.mem.get(ch.position());
        let [vx,vy,_] = self.mem.get(ch.velocity());
        let distance = vx.hypot(vy);
        if distance <= 0.001 { return false; }
        let floor = |x,y| self.room_heightmap_height(self.common.roombuffer,x,y);
        let current = floor(x,y);
        let water = self.room.room_water_level;
        let half_height = self.mem[ch.height()] as f32 * 0.4;
        let bridge_bank=self.forest_bridge_hunter_rotation(ch).is_some_and(|rotation| {
            let p=crate::world::room::RoomPlace::new([0.;3],rotation.wrapping_neg()).turn([x,y]);
            p[0].abs()<18.0 && p[1].abs()<12.0
        });
        let flooded = |ground| ground + half_height < water
            || (bridge_bank && ground<=water)
            || (self.room.room_water_type == WATER_TYPE_LAVA && ground < water);
        // Do not freeze an actor already knocked airborne, or prevent escape
        // from a flooded square. Normal small ground-bounces still qualify.
        if current > 75.0 || current < -60.0 || (z-current).abs() > 1.5 || flooded(current) {
            return false;
        }
        let drop = if script == b"CJPTATU\0" { 2.5 } else { 3.0 };
        let margin = (self.mem.get(ch.box_size())*0.35).min(0.5);
        let unsafe_floor = |ground| ground < current-drop || ground > current+CLIMB_HEIGHT
            || ground > 75.0 || ground < -60.0 || flooded(ground);
        let next = floor(x+vx,y+vy);
        let leading = floor(x+vx+vx/distance*margin,y+vy+vy/distance*margin);
        if !unsafe_floor(next) && !unsafe_floor(leading) { return false; }
        self.mem.set(ch.velocity_x(),0.0);
        self.mem.set(ch.velocity_y(),0.0);
        self.mem.set(ch.ai_timer(),1);
        self.mem.set(ch.third_event_timer(),0);
        true
    }

    /// Tells the script which buttons were pressed and released.
    fn character_run_buttons(&mut self, ch: Character) {
        for button in 0..4 {
            let (pressed, released) = (1 << button, 16 << button);

            // It's released when the time is over
            if self.mem[ch.button_timer(button)] > 0 {
                self.mem[ch.button_timer(button)] -= 1;
                if self.mem[ch.button_timer(button)] == 0 {
                    self.mem[ch.button_flags()] |= released;
                }
            }

            if self.hubbin_arts_input(ch,button,self.mem[ch.button_flags()]&pressed!=0,self.mem[ch.button_flags()]&released!=0) {
                self.mem[ch.button_flags()] &= !(pressed|released); continue;
            }
            if self.hubbin_attack_button_locked(ch,button) {
                self.mem[ch.button_flags()] &= !(pressed|released); continue;
            }
            use crate::world::hubbin::JumpInput;
            match self.hubbin_jump_input(ch, button, self.mem[ch.button_flags()] & pressed != 0, self.mem[ch.button_flags()] & released != 0) {
                JumpInput::Waiting => continue,
                JumpInput::Shadow => { self.mem[ch.button_flags()] &= !(pressed | released); continue; }
                JumpInput::Tap => { self.mem[ch.button_flags()] |= pressed; }
                JumpInput::Native => {}
            }
            self.engine.global_button_handled = false;
            if self.mem[ch.button_flags()] & pressed != 0 {
                self.mem[ch.event()] = button as u8;
                self.character_run(ch, FAST_FUNCTION_BUTTONEVENT);
                if self.engine.global_button_handled {
                    self.mem[ch.button_flags()] &= !pressed;
                }
            }

            self.engine.global_button_handled = false;
            if self.mem[ch.button_flags()] & released != 0 {
                self.mem[ch.button_flags()] &= !pressed;
                self.mem[ch.event()] = button as u8 | 8;
                self.character_run(ch, FAST_FUNCTION_BUTTONEVENT);
                if self.engine.global_button_handled {
                    self.mem[ch.button_flags()] &= !released;
                }
            }
        }
    }

    /// Turns to where the character wants to go, and starts or stops walking.  Returns whether it
    /// still has to turn more.
    fn character_turn(&mut self, ch: Character) -> bool {
        let action = self.mem[ch.action()];
        if self.mystic_rune_action(ch)
            || !self.character.action_can_turn[(action & (ACTION_MAX as u8 - 1)) as usize]
            || self.character_is_petrified(ch)
        {
            return false;
        }
        // Some characters finish what they're doing before they change between walking and standing
        let can_change = !self.character_has_flag(ch, CHAR_FINISH_ACTION);

        let [x, y] = self.character_way_to_goto(ch);
        // The giant in the real sewer has a very narrow region where the
        // entire native hull fits on the lower wooden deck. The ordinary
        // one-foot arrival buffer stops him on the higher bank instead.
        // Retain standard turning for everyone else and for armed attacks.
        let precise_gurm = matches!(action, ACTION_STAND | ACTION_WALK)
            && self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8) == b"CGURMFR\0"
            && {
                let index = self.sdf_find_filetype("SEWERBS0", SDF_FILE_IS_SRF);
                index != NULL && self.map_get(self.map.map_current_room as i32, crate::world::map::MAP_ROOM_SRF)
                    == Some(self.sdf_index_get_data(index) as i32)
            };
        let arrival = if precise_gurm { 0.0025 } else { 1.0 };
        if x * x + y * y > arrival {
            if action == ACTION_STAND {
                if can_change {
                    self.mem[ch.action()] = ACTION_WALK;
                }
                self.mem[ch.default_action()] = ACTION_WALK;
            }
            if action == ACTION_SWIM {
                self.mem[ch.action()] = ACTION_SWIM_FORWARD;
                self.mem[ch.default_action()] = ACTION_SWIM;
            }

            let wanted = (atan2(y, x) * (65535.0 / (2.0 * PI))) as i32 as u16;
            let spin = self.mem.get(ch.spin());
            let rate = self.mem.get(ch.spin_velocity());
            let difference = wanted.wrapping_sub(spin) as i16;
            let is_far = difference.unsigned_abs() >= rate;
            let new_spin = if !is_far {
                wanted
            } else if difference > 0 {
                spin.wrapping_add(rate)
            } else {
                spin.wrapping_sub(rate)
            };
            self.mem.set(ch.spin(), new_spin);
            return is_far;
        }

        if action == ACTION_WALK {
            if can_change {
                self.mem[ch.action()] = ACTION_STAND;
            }
            self.mem[ch.default_action()] = ACTION_STAND;
            self.character_hit_waypoint(ch);
        }
        false
    }

    pub fn character_way_to_goto(&self, ch: Character) -> [f32; 2] {
        let (goto, position) = (self.mem.get(ch.goto()), self.mem.get(ch.position()));
        [X, Y].map(|i| goto[i] - position[i])
    }

    /// The character is where it wanted to go.  If somebody rides on it, that one is told.
    fn character_hit_waypoint(&mut self, ch: Character) {
        let rider = self.mem.get(ch.rider());
        let mut told = ch;
        if rider < MAX_CHARACTER {
            if self.object.main_character_on[rider as usize] != 0 {
                told = Character::nth(rider as u32);
            } else {
                self.mem.set(ch.rider(), MAX_CHARACTER);
            }
        }
        self.character_event(told, EVENT_HIT_WAYPOINT);
    }

    /// Changes the velocity until there's no wall in the way, and finds the floor there.  Returns
    /// whether there was a wall.
    fn character_collide_with_room(&mut self, ch: Character) -> bool {
        if self.mem[ch.other_flags()] & OTHER_FLAG_NO_WALL_COLLIDE != 0 {
            self.mem.set(ch.floor_z(), -999.0);
            return false;
        }

        let is_little = self.character_has_flag(ch, CHAR_LITTLE_BOX);
        let box_size = if is_little { 1.0 } else { self.mem.get(ch.box_size()) };
        let mut has_hit_wall = false;
        let mut free_floor_z = None;
        for _ in 0..NUMBER_OF_COLLISION_ITERATIONS {
            let (floor_z, push) = self.character_check_walls(ch, box_size);
            let Some([push_x, push_y]) = push else {
                free_floor_z = Some(floor_z);
                break;
            };
            has_hit_wall = true;

            // The push gets the length of the velocity, and then the new velocity is a bit of both
            let [x, y, z] = self.mem.get(ch.velocity());
            let scale = sqrt((x * x + y * y) / (push_x * push_x + push_y * push_y));
            let velocity = [x * 0.80 + push_x * scale * 0.40, y * 0.80 + push_y * scale * 0.40, z];
            self.mem.set(ch.velocity(), velocity);
        }

        let floor_z = free_floor_z.unwrap_or_else(|| {
            // There's no way out, so it stays where it is
            self.mem.set(ch.velocity_x(), 0.0);
            self.mem.set(ch.velocity_y(), 0.0);
            self.mem.get(ch.floor_z())
        });
        let floor_z = self.character_floor(ch, floor_z);
        self.mem.set(ch.floor_z(), floor_z);
        has_hit_wall
    }

    /// CELLRBS1 is a 16-sided, shallow stepped basin centered at
    /// (-0.30,14.59) in authored SRF space. Its 1.75ft Gravekeeper hull
    /// can sample the upper deck while the center is still on the lower
    /// floor. Allow only the actual low rim treads, never the central
    /// pillar, chests, outside wall, a different boss or a different room.
    fn cellar_grave_basin_rim(&self, ch: Character, p: [f32;2]) -> bool {
        // Reject every other actor before any archive lookup, keeping the
        // ordinary per-character collision path at its original cost.
        if self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(ch.number())*8,8)!=b"CKGRAVE\0" {
            return false;
        }
        let n=self.map.map_current_room;
        if n>=self.map.num_map_room { return false; }
        let court=self.sdf_find_filetype("CELLRBS1",SDF_FILE_IS_SRF);
        if court==NULL { return false; }
        let data=MAP_ROOM_DATA+u32::from(n)*40;
        if self.model_slot_get_ptr(data)!=self.sdf_index_get_data(court) { return false; }
        let angle=self.mem.u16(data+8) as f32 * (2.0*PI/65536.0);
        let (sin,cos)=angle.sin_cos();
        let local=[p[0]*cos+p[1]*sin,-p[0]*sin+p[1]*cos];
        let radius=(local[0]+0.30).hypot(local[1]-14.59);
        (16.5..=22.5).contains(&radius)
    }

    fn cellar_grave_basin_step(&self,ch:Character,next:[f32;2],probe:[f32;2],z:f32,probe_floor:f32)->bool {
        if !self.cellar_grave_basin_rim(ch,next) || !self.cellar_grave_basin_rim(ch,probe) { return false; }
        let center=self.room_heightmap_height(self.common.roombuffer,next[0],next[1]);
        // Every permitted center and rim probe is on the original basin
        // surfaces, and the center still climbs no more than normal.
        (-2.72..=0.15).contains(&center) && (-2.72..=0.15).contains(&probe_floor)
            && (-2.72..=0.15).contains(&z) && (center-z).abs()<=CLIMB_HEIGHT
    }

    /// Checks some points around the character, there where its velocity takes it.  Returns the highest
    /// floor, and the way out if there's a wall.
    fn character_check_walls(&mut self, ch: Character, box_size: f32) -> (f32, Option<[f32; 2]>) {
        let [x, y, z] = self.mem.get(ch.position());
        let [velocity_x, velocity_y, _] = self.mem.get(ch.velocity());
        let mut highest = -9999.0;
        let mut push=self.room.forest.as_ref().and_then(|forest|{
            let next=[x+velocity_x,y+velocity_y];
            forest.border_push([x,y],next,box_size).or_else(||forest.pillar_push(next,box_size))
        });
        for i in (0..NUM_SINE_ENTRIES as usize).step_by(COLLISION_POINT_STEP) {
            let offset_x = self.common.sine_table[i] * box_size;
            let offset_y = self.common.cosine_table[i] * box_size;
            let [point_x, point_y] = [x + offset_x + velocity_x, y + offset_y + velocity_y];
            let floor_z = self
                .dwarf_sentinel_hall_floor(ch, point_x, point_y)
                .or_else(|| self.dwarf_resident_shop_floor(ch, point_x, point_y))
                .unwrap_or_else(|| self.room_heightmap_height(self.common.roombuffer, point_x, point_y));
            if floor_z > highest {
                highest = floor_z;
            }
            if z < floor_z - CLIMB_HEIGHT {
                if self.cellar_grave_basin_step(ch,[x+velocity_x,y+velocity_y],[point_x,point_y],z,floor_z) {
                    continue;
                }
                // Preserve the entire body hull, normal walls, and all other
                // creatures. Only a proved legal tread ahead of this Guardian
                // can be ignored as a wall; the center still must move one
                // ordinary climbable step at a time, never up a solid ledge.
                let stair = box_size >= 3.0 && self.room.forest.as_ref().is_some_and(|forest| {
                    let next = [x+velocity_x,y+velocity_y];
                    let center_floor = self.room_heightmap_height(self.common.roombuffer,next[0],next[1]);
                    (center_floor-z).abs() <= CLIMB_HEIGHT
                        && forest.guardian_stair_probe(next,[point_x,point_y],center_floor,floor_z)
                }) && {
                    let index = self.sdf_find_filetype("CJROOTBS", SDF_FILE_IS_RUN);
                    index != NULL && self.object.main_character_script_start[ch.number() as usize]
                        == self.sdf_index_get_data(index)
                };
                if stair { continue; }
                let [push_x, push_y] = push.unwrap_or([0.0; 2]);
                push = Some([push_x - offset_x, push_y - offset_y]);
            }
        }
        (highest, push)
    }

    /// Height of the floor below the middle of the character, or `floor_z` if that's higher.
    fn character_floor(&mut self, ch: Character, floor_z: f32) -> f32 {
        let [x, y, _] = self.mem.get(ch.position());
        let middle_z = self
            .dwarf_sentinel_hall_floor(ch, x, y)
            .or_else(|| self.dwarf_resident_shop_floor(ch, x, y))
            .unwrap_or_else(|| self.room_heightmap_height(self.common.roombuffer, x, y));
        // The Gravekeeper's center must traverse the actual low rim, not
        // rise instantly to the highest floor under its leading hull.
        if self.cellar_grave_basin_rim(ch,[x,y]) && (-2.72..=0.15).contains(&middle_z) {
            return middle_z;
        }
        // In the forest, a sloping surface at the edge of a collision box
        // must not make the feet or an object float above its actual center.
        if self.room.forest.as_ref().is_some_and(|f| f.is_city() || f.has_border()) && middle_z < ROOM_HEIGHTMAP_Z {
            return middle_z;
        }
        if middle_z > floor_z {
            middle_z
        } else {
            floor_z
        }
    }

    /// Keeps the character between the floor and the ceiling.  Returns whether it's on the floor.
    fn character_stay_in_room(&mut self, ch: Character) -> bool {
        if self.mem.get(ch.z()) > ROOM_CEILING_BUMP_Z {
            self.mem.set(ch.z(), ROOM_CEILING_BUMP_Z);
        }

        let floor_z = self.mem.get(ch.floor_z());
        let velocity_z = self.mem.get(ch.velocity_z());
        let is_below = self.mem.get(ch.z()) < floor_z - velocity_z + 0.25 && velocity_z < 0.0;
        if is_below {
            let raised_z = self.mem.get(ch.z()) - velocity_z + 0.25;
            self.mem.set(ch.z(), if raised_z > floor_z { floor_z } else { raised_z });
        }
        is_below
    }

    /// Pulls the character to the height that it flies at.
    fn character_hover(&mut self, ch: Character, on_ground: bool) {
        let floor_z = self.mem.get(ch.floor_z());
        let water_z = self.room.room_water_level;
        let mut lowest_z = if water_z > floor_z { water_z } else { floor_z };
        lowest_z += 1.0;
        if self.mem.get(ch.hover_z()) < lowest_z {
            self.mem.set(ch.hover_z(), self.mem.get(ch.hover_z()) * 0.80 + lowest_z * 0.20);
        }

        let waver = if self.character_is_petrified(ch) { 0.0 } else { 0.5 * self.character_waver(ch) };
        let wanted_z = waver + self.mem.get(ch.hover_z());
        let velocity_z = (wanted_z - self.mem.get(ch.z())) * 0.01 + self.mem.get(ch.velocity_z()) * 0.90;
        self.mem.set(ch.velocity_z(), if on_ground && velocity_z < 0.0 { 0.0 } else { velocity_z });
    }

    /// Goes slowly up and down between 1 and -1, not at the same time for all characters.
    fn character_waver(&self, ch: Character) -> f32 {
        let time = (self.engine.main_game_frame + ((ch.number() as u32) << 3)) & 63;
        self.common.sine_table[(time as usize) << 6]
    }

    /// Makes the directions that the character is drawn with.  Flat ones are wider, and get back their
    /// normal height after a while.
    fn character_make_matrix(&mut self, ch: Character) {
        let angle = (self.mem.get(ch.spin()) >> 4) as usize;
        let mut sine = self.common.sine_table[angle];
        let mut cosine = self.common.cosine_table[angle];
        let mut up = 1.0;

        let flatness = self.mem[ch.flatness()];
        if flatness < 255 {
            let width = (255 - flatness) as f32 * ONE_OVER_512 + 1.0;
            sine *= width;
            cosine *= width;
            up = flatness as f32 * ONE_OVER_256;
            self.mem[ch.flatness()] = flatness.saturating_add((flatness >> 4) + 1);
        }
        self.mem.set(ch.side(), [sine, -cosine, 0.0]);
        self.mem.set(ch.front(), [cosine, sine, 0.0]);
        self.mem.set(ch.up(), [0.0, 0.0, up]);
    }

    /// The velocity for the next frame.  The model has how far each frame of an action goes.
    fn character_walk(&mut self, now: &Now, is_turning: bool, in_water: bool) {
        let ch = now.ch;
        if self.mem[ch.default_action()] == ACTION_SWIM {
            self.mem[ch.default_action()] = ACTION_STAND;
        }

        let steps = now.steps(&self.mem, 1.0);
        let mut velocity = self.character_direction(ch, steps).map(|v| v * self.shape_slow(ch));
        if self.mystic_chilled(ch.number()) {
            velocity = velocity.map(|speed| speed * 0.65);
        }
        if (is_turning && self.mem[ch.more_flags()] & MORE_FLAG_FAST_TURN == 0) || in_water {
            velocity = velocity.map(|i| i * 0.5);
            if in_water && self.room.room_water_type != WATER_TYPE_WATER {
                // Sand and lava are slower than water
                velocity = velocity.map(|i| i * 0.75);
            }
        }

        // Bounces off the ground just a little bit
        let mut velocity_z = self.mem.get(ch.velocity_z());
        if velocity_z < 0.0 && !in_water {
            velocity_z *= BOUNCE_SCALE;
        }
        self.mem.set(ch.velocity(), [velocity[X], velocity[Y], velocity_z]);
    }

    /// The velocity for the next frame if it's not on the ground, where it mostly stays the same.
    fn character_fly(&mut self, now: &Now) {
        let ch = now.ch;
        let [old_x, old_y, velocity_z] = self.mem.get(ch.velocity());
        let [velocity_x, velocity_y] = if let Some(velocity) = self.shape_flight_velocity(ch) {
            velocity
        } else if (ACTION_JUMP_BEGIN..=ACTION_JUMP_END).contains(&now.action)
            || (ACTION_DOUBLE_BEGIN..=ACTION_DOUBLE_END).contains(&now.action)
        {
            // Jumping goes right to where the character wants to
            let speed = now.with_dexterity(self.mem.f32(now.frame_data + 7) * 3.75);
            let [way_x, way_y] = self.character_way_to_goto(ch);
            // The 1 is for not dividing by 0, and not shaking when it's close
            let speed = speed / (sqrt(way_x * way_x + way_y * way_y) + 1.0);
            let [push_x, push_y] = [way_x * speed, way_y * speed];
            if self.character_has_flag(ch, CHAR_HOVER_ON) {
                let friction = self.mem.get(ch.flying_friction());
                [(old_x + push_x * 0.1) * friction, (old_y + push_y * 0.1) * friction]
            } else {
                [(old_x + push_x) * 0.75, (old_y + push_y) * 0.75]
            }
        } else {
            // Swimming or hovering
            let [push_x, push_y] = self.character_direction(ch, now.steps(&self.mem, 0.025));
            [(old_x + push_x) * 0.975, (old_y + push_y) * 0.975]
        };
        self.mem.set(ch.velocity(), [velocity_x, velocity_y, velocity_z]);
    }

    /// Turns steps to the side and to the front into x and y.
    fn character_direction(&self, ch: Character, steps: [f32; 2]) -> [f32; 2] {
        let (side, front) = (self.mem.get(ch.side()), self.mem.get(ch.front()));
        [X, Y].map(|i| side[i] * steps[0] + front[i] * steps[1])
    }
}

// ---- water

impl Game {
    fn character_can_burn(&self, ch: Character) -> bool {
        self.room.room_water_type == WATER_TYPE_LAVA && (self.mem[ch.defense(DAMAGE_FIRE)] as i8) < LAVA_DEFENSE
    }

    /// How long the character can be in deep water or lava before it's hurt.
    fn character_drown_delay(&self, ch: Character) -> u8 {
        self.water.drown_delay[self.mem[ch.defense(DAMAGE_FIRE)] as usize]
    }

    /// Water, lava and sand.  Returns whether it stands on something.
    fn character_update_in_water(&mut self, now: &Now, on_ground: bool) -> bool {
        let ch = now.ch;
        if !self.character_has_flag(ch, CHAR_IN_WATER) {
            self.character_set_flag(ch, CHAR_IN_WATER, true);
            // Makes a splash
            self.character_event(ch, EVENT_HIT_WATER);
            if self.character_can_burn(ch) {
                let time = self.character_drown_delay(ch) as u16 + 15;
                self.mem.set(ch.damage_timer(), time);
            }
        }

        let mouth_z = self.mem.get(ch.z()) + now.height - 1.0;
        let is_drowning = self.character_check_drowning(ch, mouth_z);
        if !is_drowning && (self.engine.main_game_frame + ch.number() as u32) & 7 == 0 {
            self.character_event(ch, EVENT_RIPPLE);
        }

        let velocity_z = self.mem.get(ch.velocity_z());
        match self.room.room_water_type {
            WATER_TYPE_LAVA => {
                self.mem.set(ch.velocity_z(), velocity_z * 0.60);
                true
            }
            WATER_TYPE_SAND => {
                // Sinks slowly
                if velocity_z < GRAVITY * -0.5 {
                    self.mem.set(ch.velocity_z(), GRAVITY * -0.5);
                }
                true
            }
            _ => {
                self.character_swim(now, on_ground);
                self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) * 0.90);
                on_ground
            }
        }
    }

    /// Goes up to the surface, if the character can swim.
    fn character_swim(&mut self, now: &Now, on_ground: bool) {
        let ch = now.ch;
        if now.model.first(&self.mem, ACTION_SWIM) == NO_FRAME
            || self.mem[ch.hits()] == 0
            || self.character_is_petrified(ch)
        {
            return;
        }
        let z = self.mem.get(ch.z());
        let water_z = self.room.room_water_level;
        if !on_ground && z + now.height * 0.50 < water_z {
            self.mem[ch.default_action()] = ACTION_SWIM;
        }

        // The deeper it is, the faster it goes up
        let extra_depth = if now.height < 2.1 { 4.0 } else { 2.20 };
        let depth = water_z - z + extra_depth + 0.25 * self.character_waver(ch);
        let velocity_z = self.mem.get(ch.velocity_z()) - (GRAVITY * depth * 0.25);
        // Without a limit it would jump out of the water
        self.mem.set(ch.velocity_z(), if velocity_z > 2.0 { 2.0 } else { velocity_z });
    }

    fn character_update_out_of_water(&mut self, ch: Character) {
        self.character_set_flag(ch, CHAR_IN_WATER, false);
        if self.mem[ch.default_action()] == ACTION_SWIM {
            self.character_stand(ch);
        }
        self.mem[ch.drown_timer()] = 0;

        if self.mem.get(ch.z()) < ROOM_PIT_HURT_LEVEL && !self.character_has_flag(ch, CHAR_HOVER_ON) {
            // The script removes the character, with a scream
            self.character_event(ch, EVENT_FELL_IN_PIT);
        }
    }

    /// Hurts the character if it's below the water or in lava for too long.  Returns whether it's in
    /// danger.
    fn character_check_drowning(&mut self, ch: Character, mouth_z: f32) -> bool {
        let is_lava = self.room.room_water_type == WATER_TYPE_LAVA;
        let is_in_danger = if is_lava {
            self.mem.get(ch.z()) < self.room.room_water_level && self.character_can_burn(ch)
        } else {
            mouth_z < self.room.room_water_level
        };
        if !is_in_danger {
            self.mem[ch.drown_timer()] = 0;
            return false;
        }

        let can_breathe = self.mem[ch.virtue_flags()] & VIRTUE_FLAG_NO_DROWN != 0 && !is_lava;
        if self.mem[ch.hits()] > 0 && self.mem[ch.hits_max()] < 255 && !can_breathe {
            self.mem[ch.drown_timer()] += 1;
            if self.mem[ch.drown_timer()] >= self.character_drown_delay(ch) {
                self.character_drown(ch);
            }
        }
        true
    }

    fn character_drown(&mut self, ch: Character) {
        self.mem[ch.hits()] -= 1;
        self.mem[ch.hits_tapped()] += 1;
        match self.room.room_water_type {
            WATER_TYPE_SAND => {}
            WATER_TYPE_WATER => {
                self.character_show_lost_hit(ch, [255, 255, 255]);
            }
            _ => {
                if self.character_show_lost_hit(ch, [255, 50, 0]) {
                    self.mem.set(ch.damage_timer(), self.mem[ch.drown_timer()] as u16 + 15);
                }
            }
        }
        self.mem[ch.drown_timer()] = 0;

        if self.mem[ch.hits()] == 0 {
            self.character_killed_by(ch, ch.number());
        } else {
            // Makes some bubbles
            self.character_event(ch, EVENT_DROWN);
        }
    }
}

// ---- things that run out

impl Game {
    /// Returns whether the time is over now.
    fn character_count_down(&mut self, timer: Field<u16>) -> bool {
        let time = self.mem.get(timer);
        if time == 0 {
            return false;
        }
        self.mem.set(timer, time - 1);
        time == 1
    }

    fn character_update_timers(&mut self, ch: Character) {
        if self.mem[ch.collision_delay()] != 0 {
            self.mem[ch.collision_delay()] -= 1;
        }
        if self.character_count_down(ch.refresh_timer()) {
            self.character_run(ch, FAST_FUNCTION_REFRESH);
        }
        for (timer, event) in [
            (ch.event_timer(), EVENT_TIMER),
            (ch.second_event_timer(), EVENT_SECONDARY_TIMER),
            (ch.third_event_timer(), EVENT_THIRDIARY_TIMER),
        ] {
            if self.character_count_down(timer) {
                self.character_event(ch, event);
            }
        }
        self.character_count_down(ch.no_collision_timer());

        // Food lasts twice as long as its number says.  Those who have none from the start don't need any
        if self.engine.main_game_frame & 1 == 0 && self.character_count_down(ch.food()) {
            self.character_starve(ch);
        }
        self.character_update_poison(ch);
        self.character_update_petrified(ch);

        self.character_count_down(ch.damage_timer());
        self.character_count_down(ch.invincible_timer());
        self.character_count_down(ch.reload_left_timer());
        self.character_count_down(ch.reload_right_timer());
        if self.character_count_down(ch.ai_timer()) {
            if !self.tame_survival_decision(ch) {
                self.character_run(ch, FAST_FUNCTION_AISCRIPT);
                self.tame_rat_navigate(ch);
                self.late_hostile_decision(ch);
            }
        }
    }

    fn character_starve(&mut self, ch: Character) {
        // It's hurt again after a minute
        self.mem.set(ch.food(), 1800);
        if self.mem[ch.hits()] == 0 {
            return;
        }
        self.mem[ch.hits()] -= 1;
        self.mem[ch.hits_tapped()] += 1;
        self.character_show_lost_hit(ch, [255, 0, 0]);
        if self.mem[ch.hits()] == 0 {
            self.character_killed_by(ch, ch.number());
        } else {
            self.character_event(ch, EVENT_HUNGER_DAMAGED);
        }
    }

    fn character_update_poison(&mut self, ch: Character) {
        self.character_count_down(ch.poison_timer());

        // It hurts about once every 4 seconds
        let time = self.mem.get(ch.poison_timer());
        if time & 255 == 0 && time > 64 && self.mem[ch.hits()] > 0 {
            self.mem[ch.hits()] -= 1;
            self.character_show_lost_hit(ch, self.damage.damage_color_rgb[DAMAGE_ACID]);
            if self.mem[ch.hits()] == 0 {
                self.character_killed_by(ch, self.mem.get(ch.last_hit_by()));
            }
        }
    }

    fn character_update_petrified(&mut self, ch: Character) {
        if self.character_is_petrified(ch) {
            self.character_count_down(ch.petrify_timer());
            self.mem.set(ch.velocity_x(), 0.0);
            self.mem.set(ch.velocity_y(), 0.0);
        } else {
            // The combo gets smaller if the character isn't hit for a while
            self.mem[ch.combo_timer()] += 1;
            if self.mem[ch.combo_timer()] > 120 {
                self.mem[ch.combo()] = self.mem[ch.combo()].saturating_sub(1);
                self.mem[ch.combo_timer()] = 60;
            }
        }

        // The flag has how it was in the last frame
        let was_petrified = self.mem[ch.more_flags()] & MORE_FLAG_PETRIFY_ON != 0;
        match (was_petrified, self.character_is_petrified(ch)) {
            (true, false) => self.character_event(ch, EVENT_UNPETRIFIED),
            (false, true) => self.character_event(ch, EVENT_PETRIFIED),
            _ => {}
        }
        if self.character_is_petrified(ch) {
            self.mem[ch.more_flags()] |= MORE_FLAG_PETRIFY_ON;
        } else {
            self.mem[ch.more_flags()] &= !MORE_FLAG_PETRIFY_ON;
        }
    }

    /// Lets a 1 jump out of the character's head.  Returns whether there was room for it.
    fn character_show_lost_hit(&mut self, ch: Character, color: [u8; 3]) -> bool {
        let [x, y, z] = self.mem.get(ch.position());
        let top_z = z + (self.mem[ch.height()] as i32 - 1) as f32;
        let number = self.obj_spawn(PARTICLE, x, y, top_z, self.damage.pnumber_file, MAX_PARTICLE);
        let Some(part) = Particle::from_ptr(number) else { return false };
        self.mem[part.red()] = color[0];
        self.mem[part.green()] = color[1];
        self.mem[part.blue()] = color[2];
        self.mem[part.number_shown()] = 1;
        true
    }

    fn character_killed_by(&mut self, ch: Character, attacker: u16) {
        self.blessing.forget(ch.number());
        self.mystic.forget(ch.number());
        self.hubbin.forget(ch.number());
        self.damage.global_attacker = attacker;
        self.damage.global_attack_spin = self.mem.get(ch.spin()).wrapping_add(32768);
        self.character_event(ch, EVENT_DAMAGED);
    }
}

#[cfg(test)]
mod forest_pillar_collision_tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn a_forest_trunk_is_a_vertical_wall_not_a_floor() {
        let mut room = TestRoom::new();
        let srf = room.file("ELFTWN0", SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        room.map_enter_room(srf, walls, -1);
        room.obj_setup();
        let pillars: Vec<_> = room.room.forest.as_ref().unwrap().pillars().collect();
        let ([x, y], radius) = pillars
            .into_iter()
            .find(|([x, y], radius)| {
                x.abs() < 24.0
                    && y.abs() < 24.0
                    && *radius > 0.5
                    && room.room_heightmap_height(room.common.roombuffer, *x, *y) < 6.0
            })
            .expect("a real tree in the forest interior");
        let ground = room.room_heightmap_height(room.common.roombuffer, x, y);
        let player = room.spawn_player([x + radius + 2.0, y], 0);
        let crate_object = room.spawn("CCRATE", [x - radius - 2.0, y], TEAM_NEUTRAL, 64);
        for (actor, side) in [(player, 1.0), (crate_object, -1.0)] {
            let size = room.mem.get(actor.box_size());
            let pos = [x + side * (radius + size + 0.25), y];
            room.mem.set(actor.x(), pos[0]);
            room.mem.set(actor.y(), pos[1]);
            room.mem.set(actor.velocity_x(), -side * 0.5);
            for height in [ground, ground + 12.0] {
                room.mem.set(actor.z(), height);
                let (floor, push) = room.character_check_walls(actor, size);
                assert!(push.is_some_and(|p| p[0] * side > 0.0), "vertical trunk must block player/object at {height}");
                assert!(floor < ground + 3.0, "tree must not raise the floor to its branches: {floor}");
            }
        }
    }
}
